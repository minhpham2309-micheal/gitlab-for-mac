use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::Message as TungMsg;

use gitlab_for_mac::config::HostAuth;
use gitlab_for_mac::gitlab::realtime::{
    build_cable_endpoint, build_cable_endpoint_from_auth, connect_cable, CapabilityKind,
    RealtimeConfig, RealtimeError, RealtimeEvent, RealtimeHub, RealtimeTopic, TransportState,
};
use gitlab_for_mac::gitlab::{job_is_live, pipeline_is_live, GitLab};

const TEST_TOKEN: &str = "test-bearer-fixture-01";

#[derive(Clone)]
enum MockVersionResp {
    Json { version: String, revision: String },
    Status(u16, String),
    Redirect(String),
    Oversized,
}

#[derive(Clone)]
enum MockCableMode {
    Accept,
    Status(u16, String),
    Redirect(String),
}

#[derive(Clone)]
enum ServerCmd {
    PushTopic { substr: String, payload: Value },
    SendRawText(String),
    Disconnect { reconnect: bool },
    Flood(usize),
}

struct MockState {
    version_resp: Mutex<MockVersionResp>,
    cable_mode: Mutex<MockCableMode>,
    ws_connections: AtomicUsize,
    active_ws: AtomicUsize,
    cable_attempts: AtomicUsize,
    captured_headers: Mutex<Vec<HashMap<String, String>>>,
    received_cmds: Mutex<Vec<Value>>,
    reject_project_ids: Mutex<HashSet<u64>>,
    schema_error_fields: Mutex<HashSet<String>>,
    send_pings: AtomicBool,
    ping_interval: Duration,
    cmd_tx: broadcast::Sender<ServerCmd>,
}

struct MockServer {
    addr: SocketAddr,
    state: Arc<MockState>,
    _task: tokio::task::JoinHandle<()>,
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self._task.abort();
    }
}

impl MockServer {
    async fn start(version: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (cmd_tx, _) = broadcast::channel(256);
        let state = Arc::new(MockState {
            version_resp: Mutex::new(MockVersionResp::Json {
                version: version.into(),
                revision: "rev1".into(),
            }),
            cable_mode: Mutex::new(MockCableMode::Accept),
            ws_connections: AtomicUsize::new(0),
            active_ws: AtomicUsize::new(0),
            cable_attempts: AtomicUsize::new(0),
            captured_headers: Mutex::new(Vec::new()),
            received_cmds: Mutex::new(Vec::new()),
            reject_project_ids: Mutex::new(HashSet::new()),
            schema_error_fields: Mutex::new(HashSet::new()),
            send_pings: AtomicBool::new(true),
            ping_interval: Duration::from_millis(60),
            cmd_tx,
        });
        let st = Arc::clone(&state);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let st_conn = Arc::clone(&st);
                tokio::spawn(handle_conn(stream, st_conn));
            }
        });
        Self { addr, state, _task: task }
    }

    fn client(&self) -> GitLab {
        let auth = HostAuth {
            hostname: format!("127.0.0.1:{}", self.addr.port()),
            api_host: format!("127.0.0.1:{}", self.addr.port()),
            api_protocol: "http".into(),
            token: TEST_TOKEN.into(),
            user: Some("alice".into()),
        };
        GitLab::new(auth).unwrap()
    }
}

fn fast_config() -> RealtimeConfig {
    RealtimeConfig {
        ping_timeout: Duration::from_millis(300),
        upgrade_probe_interval: Duration::from_secs(600),
        manual_probe_cooldown: Duration::ZERO,
        anti_flap_cooldown: Duration::ZERO,
        healthy_reset_window: Duration::from_millis(120),
        base_backoff: Duration::from_millis(40),
        max_backoff: Duration::from_millis(120),
        max_frames_per_sec: 200,
    }
}

async fn peek_http_request(stream: &TcpStream) -> Option<(String, HashMap<String, String>)> {
    let mut buf = [0u8; 4096];
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let n = stream.peek(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        if let Some(pos) = buf[..n].windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..pos]);
            let mut lines = head.lines();
            let req_line = lines.next()?;
            let path = req_line.split_whitespace().nth(1)?.to_owned();
            let mut headers = HashMap::new();
            for line in lines {
                if let Some((k, v)) = line.split_once(':') {
                    headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
                }
            }
            return Some((path, headers));
        }
        if Instant::now() >= deadline {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn drain_http_head(stream: &mut TcpStream) {
    let mut buf = [0u8; 4096];
    let mut total = 0;
    while total < buf.len() {
        let Ok(n) = stream.read(&mut buf[total..]).await else { break; };
        if n == 0 { break; }
        total += n;
        if buf[..total].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
}

async fn write_http(stream: &mut TcpStream, status: &str, headers: &[(&str, &str)], body: &[u8]) {
    let mut raw = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
    for (k, v) in headers {
        raw.push_str(&format!("{k}: {v}\r\n"));
    }
    raw.push_str("\r\n");
    let _ = stream.write_all(raw.as_bytes()).await;
    let _ = stream.write_all(body).await;
    let _ = stream.shutdown().await;
}

async fn handle_conn(mut stream: TcpStream, state: Arc<MockState>) {
    let Some((path, headers)) = peek_http_request(&stream).await else { return; };
    if path.starts_with("/api/v4/version") {
        drain_http_head(&mut stream).await;
        let resp = state.version_resp.lock().unwrap().clone();
        match resp {
            MockVersionResp::Json { version, revision } => {
                let body = json!({ "version": version, "revision": revision }).to_string();
                write_http(&mut stream, "200 OK", &[("Content-Type", "application/json")], body.as_bytes()).await;
            }
            MockVersionResp::Status(code, body) => {
                write_http(&mut stream, &format!("{code} Error"), &[("Content-Type", "text/plain")], body.as_bytes()).await;
            }
            MockVersionResp::Redirect(loc) => {
                write_http(&mut stream, "302 Found", &[("Location", &loc)], b"").await;
            }
            MockVersionResp::Oversized => {
                let big = vec![b'x'; 20 * 1024];
                write_http(&mut stream, "200 OK", &[("Content-Type", "application/json")], &big).await;
            }
        }
        return;
    }

    if path.ends_with("/-/cable") {
        state.cable_attempts.fetch_add(1, Ordering::SeqCst);
        state.captured_headers.lock().unwrap().push(headers);
        let mode = state.cable_mode.lock().unwrap().clone();
        match mode {
            MockCableMode::Status(code, body) => {
                drain_http_head(&mut stream).await;
                write_http(&mut stream, &format!("{code} Error"), &[("Content-Type", "text/plain")], body.as_bytes()).await;
                return;
            }
            MockCableMode::Redirect(loc) => {
                drain_http_head(&mut stream).await;
                write_http(&mut stream, "302 Found", &[("Location", &loc)], b"").await;
                return;
            }
            MockCableMode::Accept => {}
        }
        #[allow(clippy::result_large_err)]
        let callback = |req: &Request, mut resp: Response| -> Result<Response, ErrorResponse> {
            if let Some(proto) = req.headers().get("sec-websocket-protocol") {
                resp.headers_mut().insert("sec-websocket-protocol", proto.clone());
            }
            Ok(resp)
        };
        let Ok(mut ws) = tokio_tungstenite::accept_hdr_async(stream, callback).await else { return; };
        state.ws_connections.fetch_add(1, Ordering::SeqCst);
        state.active_ws.fetch_add(1, Ordering::SeqCst);
        let _ = ws.send(TungMsg::Text(r#"{"type":"welcome"}"#.into())).await;
        run_ws_loop(&mut ws, &state).await;
        state.active_ws.fetch_sub(1, Ordering::SeqCst);
        return;
    }

    drain_http_head(&mut stream).await;
    write_http(&mut stream, "404 Not Found", &[], b"not found").await;
}

async fn run_ws_loop(
    ws: &mut tokio_tungstenite::WebSocketStream<TcpStream>,
    state: &Arc<MockState>,
) {
    let mut cmd_rx = state.cmd_tx.subscribe();
    let mut subs: Vec<String> = Vec::new();
    let mut ping_tick = tokio::time::interval(state.ping_interval);

    loop {
        tokio::select! {
            _ = ping_tick.tick() => {
                if state.send_pings.load(Ordering::SeqCst)
                    && ws.send(TungMsg::Text(r#"{"type":"ping","message":1}"#.into())).await.is_err()
                {
                    break;
                }
            }
            cmd = cmd_rx.recv() => {
                let Ok(cmd) = cmd else { continue; };
                match cmd {
                    ServerCmd::PushTopic { substr, payload } => {
                        for id in subs.iter().filter(|s| s.contains(&substr)) {
                            let frame = json!({ "identifier": id, "message": payload }).to_string();
                            if ws.send(TungMsg::Text(frame.into())).await.is_err() { return; }
                        }
                    }
                    ServerCmd::SendRawText(raw) => {
                        if ws.send(TungMsg::Text(raw.into())).await.is_err() { return; }
                    }
                    ServerCmd::Disconnect { reconnect } => {
                        let f = json!({ "type": "disconnect", "reconnect": reconnect, "reason": "server" }).to_string();
                        let _ = ws.send(TungMsg::Text(f.into())).await;
                        return;
                    }
                    ServerCmd::Flood(count) => {
                        for i in 0..count {
                            let f = json!({ "type": "ping", "message": i }).to_string();
                            if ws.send(TungMsg::Text(f.into())).await.is_err() { return; }
                        }
                    }
                }
            }
            msg = ws.next() => {
                match msg {
                    Some(Ok(TungMsg::Text(txt))) => {
                        let Ok(val) = serde_json::from_str::<Value>(txt.as_str()) else { continue; };
                        state.received_cmds.lock().unwrap().push(val.clone());
                        let command = val.get("command").and_then(Value::as_str).unwrap_or("");
                        let Some(id) = val.get("identifier").and_then(Value::as_str) else { continue; };
                        if command == "subscribe" {
                            let rejected = state.reject_project_ids.lock().unwrap().iter().any(|pid| {
                                id.contains(&format!("gid://gitlab/Project/{pid}"))
                            });
                            if rejected {
                                let rej = json!({ "type": "reject_subscription", "identifier": id }).to_string();
                                let _ = ws.send(TungMsg::Text(rej.into())).await;
                                continue;
                            }
                            subs.push(id.to_owned());
                            let conf = json!({ "type": "confirm_subscription", "identifier": id }).to_string();
                            if ws.send(TungMsg::Text(conf.into())).await.is_err() { break; }
                            let err_field = state.schema_error_fields.lock().unwrap().iter().find(|f| id.contains(f.as_str())).cloned();
                            if let Some(field) = err_field {
                                let err_msg = json!({
                                    "identifier": id,
                                    "message": { "result": { "errors": [{ "message": format!("Field '{field}' doesn't exist on type 'Subscription'") }] } }
                                }).to_string();
                                let _ = ws.send(TungMsg::Text(err_msg.into())).await;
                            }
                        } else if command == "unsubscribe" {
                            subs.retain(|s| s != id);
                        }
                    }
                    Some(Ok(TungMsg::Close(_))) | Some(Err(_)) | None => break,
                    _ => {}
                }
            }
        }
    }
}

async fn wait_until<F: Fn() -> bool>(timeout: Duration, pred: F) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
    pred()
}

// Scenario #1, #2, #3, #5: URL sanitization, headers, redirect blocking, 16 KiB cap, redaction.
#[tokio::test]
async fn security_url_headers_no_redirect_cap_and_token_redaction() {
    // 1. URL sanitization & subpath preservation
    let dummy_origin = url::Url::parse("https://gitlab.example.com").unwrap().origin();
    for (proto, host) in [
        ("http", "gitlab.example.com"),
        ("https", "gitlab.example.com?q=1"),
        ("https", "gitlab.example.com#h"),
        ("https", "u:p@gitlab.example.com"),
        ("https", "gitlab.example.com/a/../b"),
    ] {
        let auth = HostAuth {
            hostname: "gitlab.example.com".into(),
            api_host: host.into(),
            api_protocol: proto.into(),
            token: TEST_TOKEN.into(),
            user: None,
        };
        let origin = auth.origin().unwrap_or_else(|_| dummy_origin.clone());
        assert!(build_cable_endpoint_from_auth(&auth, &origin).is_err());
    }
    let sub = HostAuth {
        hostname: "gitlab.example.com".into(),
        api_host: "gitlab.example.com/sub".into(),
        api_protocol: "https".into(),
        token: TEST_TOKEN.into(),
        user: None,
    };
    let ep = build_cable_endpoint(&GitLab::new(sub).unwrap()).unwrap();
    assert_eq!(ep.cable_url.as_str(), "wss://gitlab.example.com/sub/-/cable");

    // 2. Handshake headers (Authorization: Bearer, Origin, Sec-WebSocket-Protocol, no PRIVATE-TOKEN)
    let srv = MockServer::start("18.6.0-ee").await;
    let client = srv.client();
    let hub = RealtimeHub::with_config(client.clone(), 1, tokio::runtime::Handle::current(), fast_config());
    let _lease = hub.subscribe(RealtimeTopic::CiPipelineStatuses { project_id: 1 });
    assert!(wait_until(Duration::from_secs(2), || {
        hub.is_topic_live(&RealtimeTopic::CiPipelineStatuses { project_id: 1 })
    }).await);
    let headers = srv.state.captured_headers.lock().unwrap().first().cloned().unwrap();
    assert_eq!(headers.get("authorization").map(String::as_str), Some("Bearer test-bearer-fixture-01"));
    assert_eq!(headers.get("origin").map(String::as_str), Some(format!("http://127.0.0.1:{}", srv.addr.port()).as_str()));
    assert_eq!(headers.get("sec-websocket-protocol").map(String::as_str), Some("actioncable-v1-json"));
    assert!(!headers.contains_key("private-token"));

    // 5. Debug redaction on hub
    assert!(!format!("{hub:?}").contains(TEST_TOKEN));
    drop(_lease);
    drop(hub);

    // 3. No redirect leakage on BOTH WS and GET /version + 16 KiB body cap
    let sink_hits = Arc::new(AtomicUsize::new(0));
    let sink_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let sink_addr = sink_listener.local_addr().unwrap();
    let sink_hits_bg = Arc::clone(&sink_hits);
    let sink_task = tokio::spawn(async move {
        while let Ok((mut s, _)) = sink_listener.accept().await {
            sink_hits_bg.fetch_add(1, Ordering::SeqCst);
            write_http(&mut s, "200 OK", &[], b"ok").await;
        }
    });
    *srv.state.cable_mode.lock().unwrap() = MockCableMode::Redirect(format!("http://{sink_addr}/steal"));
    *srv.state.version_resp.lock().unwrap() = MockVersionResp::Redirect(format!("http://{sink_addr}/steal"));
    let ep_local = build_cable_endpoint(&client).unwrap();
    assert!(matches!(connect_cable(&client, &ep_local).await, Err(RealtimeError::RedirectBlocked(302))));
    assert!(client.server_version().await.is_err());
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(sink_hits.load(Ordering::SeqCst), 0, "redirect target must receive 0 requests");
    sink_task.abort();

    // Oversized /version (> 16 KiB) rejected
    *srv.state.version_resp.lock().unwrap() = MockVersionResp::Oversized;
    assert!(client.server_version().await.is_err());

    // 5b. Echoed Bearer token in HTTP 500 body never leaks in RealtimeError or GitLabError
    let echoed = format!("upstream failed Authorization: Bearer {TEST_TOKEN}");
    *srv.state.cable_mode.lock().unwrap() = MockCableMode::Status(500, echoed.clone());
    *srv.state.version_resp.lock().unwrap() = MockVersionResp::Status(500, echoed);
    let ws_err = connect_cable(&client, &ep_local).await.unwrap_err();
    assert_eq!(ws_err, RealtimeError::HandshakeStatus(500));
    assert!(!format!("{ws_err:?}").contains(TEST_TOKEN));
    let ver_err = client.server_version().await.unwrap_err();
    assert!(!ver_err.to_string().contains(TEST_TOKEN));
}

// Scenario #4, #6, #7, #8, #9: Multiplexing, RAII drop, enum normalization, oversized/flood, watchdog, disconnect, Lagged, Drop abort.
#[tokio::test]
async fn multiplexing_normalization_watchdog_flood_lagged_and_teardown() {
    let srv = MockServer::start("18.6.0-ee").await;
    let mut cfg = fast_config();
    cfg.max_frames_per_sec = 40;
    let hub = RealtimeHub::with_config(srv.client(), 9, tokio::runtime::Handle::current(), cfg);
    let mut events = hub.events();

    let t1 = RealtimeTopic::CiPipelineStatuses { project_id: 10 };
    let t2 = RealtimeTopic::CiJobStatus { job_id: 77 };
    let t3 = RealtimeTopic::NoteableNotes { project_id: 10, noteable_type: "merge_request", noteable_id: 500 };
    let l1 = hub.subscribe(t1.clone());
    let l2 = hub.subscribe(t2.clone());
    let l3 = hub.subscribe(t3.clone());
    assert!(wait_until(Duration::from_secs(2), || {
        hub.is_topic_live(&t1) && hub.is_topic_live(&t2) && hub.is_topic_live(&t3)
    }).await);
    assert_eq!(srv.state.ws_connections.load(Ordering::SeqCst), 1, "3 leases share 1 WS socket");

    // 7. GraphQL UPPER_SNAKE_CASE normalization
    let _ = srv.state.cmd_tx.send(ServerCmd::PushTopic {
        substr: "ciJobStatusUpdated".into(),
        payload: json!({ "result": { "data": { "ciJobStatusUpdated": { "id": "gid://gitlab/Ci::Build/77", "status": "RUNNING" } } } }),
    });
    let _ = srv.state.cmd_tx.send(ServerCmd::PushTopic {
        substr: "ciJobStatusUpdated".into(),
        payload: json!({ "result": { "data": { "ciJobStatusUpdated": { "id": "gid://gitlab/Ci::Build/77", "status": "SUCCESS" } } } }),
    });
    let _ = srv.state.cmd_tx.send(ServerCmd::PushTopic {
        substr: "ciPipelineStatusesUpdated".into(),
        payload: json!({ "result": { "data": { "ciPipelineStatusesUpdated": { "id": "gid://gitlab/Ci::Pipeline/88", "status": "CANCELLING" } } } }),
    });
    let mut saw_running = false;
    let mut saw_success = false;
    let mut saw_canceling = false;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && !(saw_running && saw_success && saw_canceling) {
        if let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_millis(200), events.recv()).await {
            match ev {
                RealtimeEvent::JobStatusUpdated { job_id: 77, status, .. } if status == "running" => {
                    assert!(job_is_live(&status));
                    saw_running = true;
                }
                RealtimeEvent::JobStatusUpdated { job_id: 77, status, .. } if status == "success" => {
                    assert!(!job_is_live(&status));
                    saw_success = true;
                }
                RealtimeEvent::PipelineUpdated { pipeline_id: 88, status, .. } if status == "canceling" => {
                    assert!(pipeline_is_live(&status));
                    saw_canceling = true;
                }
                _ => {}
            }
        }
    }
    assert!(saw_running && saw_success && saw_canceling);

    // 6. Drop 1 lease sends unsubscribe; drop all leases closes idle socket
    drop(l3);
    assert!(wait_until(Duration::from_secs(2), || {
        srv.state.received_cmds.lock().unwrap().iter().any(|c| {
            c.get("command").and_then(Value::as_str) == Some("unsubscribe")
                && c.get("identifier").and_then(Value::as_str).is_some_and(|s| s.contains("NotesChannel"))
        })
    }).await);
    assert_eq!(srv.state.ws_connections.load(Ordering::SeqCst), 1);

    // 8a. Ping watchdog triggers reconnect + Reconnected event
    srv.state.send_pings.store(false, Ordering::SeqCst);
    let mut saw_reconnected = false;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && !saw_reconnected {
        if let Ok(Ok(RealtimeEvent::Reconnected { host_epoch: 9 })) =
            tokio::time::timeout(Duration::from_millis(150), events.recv()).await
        {
            saw_reconnected = true;
        }
    }
    srv.state.send_pings.store(true, Ordering::SeqCst);
    assert!(saw_reconnected, "ping watchdog must reconnect and emit Reconnected");
    assert!(srv.state.ws_connections.load(Ordering::SeqCst) >= 2);
    assert!(wait_until(Duration::from_secs(2), || hub.is_topic_live(&t1)).await);

    // 4a. Oversized WS frame (> 512 KiB) triggers safe disconnect + reconnect
    let conns_before = srv.state.ws_connections.load(Ordering::SeqCst);
    let _ = srv.state.cmd_tx.send(ServerCmd::SendRawText("x".repeat(600 * 1024)));
    assert!(wait_until(Duration::from_secs(2), || {
        srv.state.ws_connections.load(Ordering::SeqCst) > conns_before && hub.is_topic_live(&t1)
    }).await);

    // 4b. Frame flood trips rate-limit disconnect
    let conns_before = srv.state.ws_connections.load(Ordering::SeqCst);
    let _ = srv.state.cmd_tx.send(ServerCmd::Flood(60));
    assert!(wait_until(Duration::from_secs(2), || {
        srv.state.ws_connections.load(Ordering::SeqCst) > conns_before && hub.is_topic_live(&t1)
    }).await);

    // Drop remaining leases -> idle disconnect
    drop(l1);
    drop(l2);
    assert!(wait_until(Duration::from_secs(2), || {
        hub.transport_state() == TransportState::Idle && srv.state.active_ws.load(Ordering::SeqCst) == 0
    }).await);

    // 8c. disconnect { reconnect: false } halts reconnects and emits TransportStateChanged
    let l_halt = hub.subscribe(t1.clone());
    assert!(wait_until(Duration::from_secs(2), || hub.is_topic_live(&t1)).await);
    let _ = srv.state.cmd_tx.send(ServerCmd::Disconnect { reconnect: false });
    assert!(wait_until(Duration::from_secs(2), || hub.transport_state() == TransportState::Halted).await);
    let conns_halted = srv.state.ws_connections.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(180)).await;
    assert_eq!(srv.state.ws_connections.load(Ordering::SeqCst), conns_halted, "Halted hub must not reconnect");
    drop(l_halt);
    drop(hub);

    // 8b (Lag test) & 9 (Drop teardown):
    let mut burst_cfg = fast_config();
    burst_cfg.max_frames_per_sec = 500;
    let hub2 = RealtimeHub::with_config(srv.client(), 10, tokio::runtime::Handle::current(), burst_cfg);
    let mut lag_rx = hub2.events();
    let _l_burst = hub2.subscribe(t1.clone());
    assert!(wait_until(Duration::from_secs(2), || hub2.is_topic_live(&t1)).await);
    for i in 0..150u64 {
        let _ = srv.state.cmd_tx.send(ServerCmd::PushTopic {
            substr: "ciPipelineStatusesUpdated".into(),
            payload: json!({ "result": { "data": { "ciPipelineStatusesUpdated": { "id": format!("gid://gitlab/Ci::Pipeline/{i}"), "status": "RUNNING" } } } }),
        });
    }
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert!(matches!(lag_rx.recv().await, Err(broadcast::error::RecvError::Lagged(_))));
    assert!(lag_rx.recv().await.is_ok(), "receiver continues after Lagged");

    // 9. Dropping hub aborts actor immediately and closes server socket
    drop(hub2);
    assert!(wait_until(Duration::from_secs(2), || srv.state.active_ws.load(Ordering::SeqCst) == 0).await);
}

// Scenario #10, #11, #12, #13, #14: Bidirectional self-hosted adaptation, 3x500, proxy recovery, hidden /version.
#[tokio::test]
async fn bidirectional_upgrade_rollback_500_proxy_recovery_and_hidden_version() {
    // 10. < 16.7 skips WS -> auto-upgrades to 18.6+
    let srv = MockServer::start("16.5.0-ee").await;
    let hub = RealtimeHub::with_config(srv.client(), 1, tokio::runtime::Handle::current(), fast_config());
    let t_pipes = RealtimeTopic::CiPipelineStatuses { project_id: 1 };
    let t_mr = RealtimeTopic::MrMergeStatus { mr_id: 50 };
    let t_notes = RealtimeTopic::NoteableNotes { project_id: 1, noteable_type: "merge_request", noteable_id: 50 };
    let _l1 = hub.subscribe(t_pipes.clone());
    assert!(wait_until(Duration::from_secs(2), || hub.transport_state() == TransportState::Degraded).await);
    assert_eq!(srv.state.cable_attempts.load(Ordering::SeqCst), 0, "<16.7 must make 0 WS attempts");

    *srv.state.version_resp.lock().unwrap() = MockVersionResp::Json { version: "18.6.0-ee".into(), revision: "rev2".into() };
    hub.trigger_upgrade_probe();
    assert!(wait_until(Duration::from_secs(2), || hub.is_topic_live(&t_pipes)).await);

    // 11a. Rollback 18.7 -> 17.8 downgrades CiPipelineStatuses while keeping MR + Notes live
    let _l_mr = hub.subscribe(t_mr.clone());
    let _l_notes = hub.subscribe(t_notes.clone());
    assert!(wait_until(Duration::from_secs(2), || hub.is_topic_live(&t_mr) && hub.is_topic_live(&t_notes)).await);
    *srv.state.version_resp.lock().unwrap() = MockVersionResp::Json { version: "17.8.0-ee".into(), revision: "rev3".into() };
    hub.trigger_upgrade_probe();
    assert!(wait_until(Duration::from_secs(2), || !hub.capability_supported(CapabilityKind::CiPipelineStatuses)).await);
    assert!(!hub.is_topic_live(&t_pipes));
    assert!(hub.is_topic_live(&t_mr));
    assert!(hub.is_topic_live(&t_notes));
    drop((_l1, _l_mr, _l_notes, hub));

    // 11b. Per-project reject_subscription does NOT poison host capabilities for other projects
    let srv_rej = MockServer::start("18.6.0-ee").await;
    srv_rej.state.reject_project_ids.lock().unwrap().insert(1);
    let hub_rej = RealtimeHub::with_config(srv_rej.client(), 2, tokio::runtime::Handle::current(), fast_config());
    let p1 = RealtimeTopic::CiPipelineStatuses { project_id: 1 };
    let p2 = RealtimeTopic::CiPipelineStatuses { project_id: 2 };
    let _lp1 = hub_rej.subscribe(p1.clone());
    let _lp2 = hub_rej.subscribe(p2.clone());
    assert!(wait_until(Duration::from_secs(2), || hub_rej.is_topic_live(&p2)).await);
    assert!(!hub_rej.is_topic_live(&p1));
    assert!(hub_rej.capability_supported(CapabilityKind::CiPipelineStatuses));
    drop((_lp1, _lp2, hub_rej));

    // 12. 16.8 3x HTTP 500 soft circuit-break
    let srv_500 = MockServer::start("16.8.0-ee").await;
    *srv_500.state.cable_mode.lock().unwrap() = MockCableMode::Status(500, "boom".into());
    let hub_500 = RealtimeHub::with_config(srv_500.client(), 3, tokio::runtime::Handle::current(), fast_config());
    let _l500 = hub_500.subscribe(t_mr.clone());
    assert!(wait_until(Duration::from_secs(2), || srv_500.state.cable_attempts.load(Ordering::SeqCst) == 3).await);
    tokio::time::sleep(Duration::from_millis(220)).await;
    assert_eq!(srv_500.state.cable_attempts.load(Ordering::SeqCst), 3, "must stop hammering after 3x500");
    assert_eq!(hub_500.transport_state(), TransportState::Degraded);
    drop((_l500, hub_500));

    // 13. Proxy block (404) & recovery on SAME version (new == old)
    let srv_px = MockServer::start("18.6.0-ee").await;
    *srv_px.state.cable_mode.lock().unwrap() = MockCableMode::Status(404, "not found".into());
    let hub_px = RealtimeHub::with_config(srv_px.client(), 4, tokio::runtime::Handle::current(), fast_config());
    let _lpx = hub_px.subscribe(t_pipes.clone());
    assert!(wait_until(Duration::from_secs(2), || {
        srv_px.state.cable_attempts.load(Ordering::SeqCst) == 1 && hub_px.transport_state() == TransportState::Degraded
    }).await);
    *srv_px.state.cable_mode.lock().unwrap() = MockCableMode::Accept;
    hub_px.trigger_upgrade_probe();
    assert!(wait_until(Duration::from_secs(2), || hub_px.is_topic_live(&t_pipes)).await);
    drop((_lpx, hub_px));

    // 14. Hidden /api/v4/version (403) -> runtime-only probing downgrades only unknown GraphQL fields
    let srv_hid = MockServer::start("18.6.0-ee").await;
    *srv_hid.state.version_resp.lock().unwrap() = MockVersionResp::Status(403, "forbidden".into());
    srv_hid.state.schema_error_fields.lock().unwrap().insert("ciPipelineStatusesUpdated".into());
    let hub_hid = RealtimeHub::with_config(srv_hid.client(), 5, tokio::runtime::Handle::current(), fast_config());
    let _lh1 = hub_hid.subscribe(t_pipes.clone());
    let _lh2 = hub_hid.subscribe(t_mr.clone());
    assert!(wait_until(Duration::from_secs(2), || {
        !hub_hid.capability_supported(CapabilityKind::CiPipelineStatuses) && hub_hid.is_topic_live(&t_mr)
    }).await);
    assert!(!hub_hid.is_topic_live(&t_pipes));
    assert!(hub_hid.capability_supported(CapabilityKind::MrMergeStatus));
}
