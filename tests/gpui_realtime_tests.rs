use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use gpui_kit::{
    component::diff::{DiffLinePosition, DiffSide},
    px, size,
    test::TestWindowExt as _,
    AppContext as _, Bounds, TestAppContext, WindowBounds, WindowOptions,
};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::Message as TungMsg;

use gitlab_for_mac::config::HostAuth;
use gitlab_for_mac::gitlab::realtime::{RealtimeConfig, RealtimeTopic};
use gitlab_for_mac::gitlab::{Project, ProjectPermissions, User, ACCESS_MAINTAINER};
use gitlab_for_mac::gpui_app::{init_app, shell::AppShell, state::AppState};
use gitlab_for_mac::nav::Screen;
use gitlab_for_mac::prefs::Prefs;
use gitlab_for_mac::runtime::runtime_handle;

const TEST_TOKEN: &str = "test-bearer-fixture-gpui";

#[derive(Clone)]
enum WsCmd {
    Push { substr: String, payload: Value },
    DisconnectNoReconnect,
}

struct MockGitLabState {
    mr_sha: String,
    diff_body: String,
    discussions: Vec<Value>,
    pipelines: Vec<Value>,
    jobs: Vec<Value>,
    trace_body: String,
    cmd_tx: broadcast::Sender<WsCmd>,
}

struct MockGitLabServer {
    addr: SocketAddr,
    state: Arc<Mutex<MockGitLabState>>,
    cmd_tx: broadcast::Sender<WsCmd>,
    _task: tokio::task::JoinHandle<()>,
}

impl Drop for MockGitLabServer {
    fn drop(&mut self) {
        self._task.abort();
    }
}

impl MockGitLabServer {
    fn start() -> Self {
        let rt = runtime_handle();
        rt.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let (cmd_tx, _) = broadcast::channel(32);
            let state = Arc::new(Mutex::new(MockGitLabState {
                mr_sha: "sha11111111".into(),
                diff_body: "@@ -1,1 +1,2 @@\n fn main() {}\n+let a = 1;\n".into(),
                discussions: vec![json!({
                    "id": "disc-1",
                    "individual_note": false,
                    "notes": [{
                        "id": 101,
                        "body": "Initial review comment",
                        "author": { "id": 7, "username": "alice", "name": "Alice Dev" },
                        "system": false,
                        "resolvable": true,
                        "resolved": false
                    }]
                })],
                pipelines: vec![json!({
                    "id": 2001, "iid": 20, "status": "success", "ref": "main",
                    "sha": "aaaa11112222", "web_url": "https://gitlab.example.com/acme/demo/-/pipelines/2001"
                })],
                jobs: vec![json!({
                    "id": 12, "name": "unit-test", "status": "running", "stage": "test",
                    "web_url": "https://gitlab.example.com/acme/demo/-/jobs/12",
                    "allow_failure": false
                })],
                trace_body: "line 1\n".into(),
                cmd_tx: cmd_tx.clone(),
            }));
            let st_bg = Arc::clone(&state);
            let task = tokio::spawn(async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let st_conn = Arc::clone(&st_bg);
                    tokio::spawn(handle_mock_conn(stream, st_conn));
                }
            });
            Self { addr, state, cmd_tx, _task: task }
        })
    }

    fn host_auth(&self) -> HostAuth {
        HostAuth {
            hostname: format!("127.0.0.1:{}", self.addr.port()),
            api_host: format!("127.0.0.1:{}", self.addr.port()),
            api_protocol: "http".into(),
            token: TEST_TOKEN.into(),
            user: Some("alice".into()),
        }
    }
}

async fn peek_path(stream: &TcpStream) -> Option<(String, String)> {
    let mut buf = [0u8; 4096];
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let n = stream.peek(&mut buf).await.ok()?;
        if n == 0 { return None; }
        if let Some(pos) = buf[..n].windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..pos]);
            let req_line = head.lines().next()?;
            let mut parts = req_line.split_whitespace();
            let method = parts.next()?.to_owned();
            let path = parts.next()?.to_owned();
            return Some((method, path));
        }
        if Instant::now() >= deadline { return None; }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn read_http_head(stream: &mut TcpStream) -> String {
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
    String::from_utf8_lossy(&buf[..total]).into_owned()
}

async fn send_json(stream: &mut TcpStream, body: &Value) {
    let raw_body = body.to_string();
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        raw_body.len(),
        raw_body
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.shutdown().await;
}

async fn handle_mock_conn(mut stream: TcpStream, state: Arc<Mutex<MockGitLabState>>) {
    let Some((_method, path)) = peek_path(&stream).await else { return; };
    if path.ends_with("/-/cable") {
        #[allow(clippy::result_large_err)]
        let cb = |req: &Request, mut resp: Response| -> Result<Response, ErrorResponse> {
            if let Some(p) = req.headers().get("sec-websocket-protocol") {
                resp.headers_mut().insert("sec-websocket-protocol", p.clone());
            }
            Ok(resp)
        };
        let Ok(mut ws) = tokio_tungstenite::accept_hdr_async(stream, cb).await else { return; };
        let _ = ws.send(TungMsg::Text(r#"{"type":"welcome"}"#.into())).await;
        let mut rx = state.lock().unwrap().cmd_tx.subscribe();
        let mut subs: Vec<String> = Vec::new();
        let mut ping = tokio::time::interval(Duration::from_millis(80));
        loop {
            tokio::select! {
                _ = ping.tick() => {
                    if ws.send(TungMsg::Text(r#"{"type":"ping","message":1}"#.into())).await.is_err() { break; }
                }
                cmd = rx.recv() => {
                    let Ok(cmd) = cmd else { continue; };
                    match cmd {
                        WsCmd::Push { substr, payload } => {
                            for id in subs.iter().filter(|s| s.contains(&substr)) {
                                let frame = json!({ "identifier": id, "message": payload }).to_string();
                                if ws.send(TungMsg::Text(frame.into())).await.is_err() { return; }
                            }
                        }
                        WsCmd::DisconnectNoReconnect => {
                            let f = json!({ "type": "disconnect", "reconnect": false }).to_string();
                            let _ = ws.send(TungMsg::Text(f.into())).await;
                            return;
                        }
                    }
                }
                msg = ws.next() => match msg {
                    Some(Ok(TungMsg::Text(txt))) => {
                        let Ok(v) = serde_json::from_str::<Value>(txt.as_str()) else { continue; };
                        let c = v.get("command").and_then(Value::as_str).unwrap_or("");
                        let Some(id) = v.get("identifier").and_then(Value::as_str) else { continue; };
                        if c == "subscribe" {
                            subs.push(id.to_owned());
                            let _ = ws.send(TungMsg::Text(json!({ "type": "confirm_subscription", "identifier": id }).to_string().into())).await;
                        } else if c == "unsubscribe" {
                            subs.retain(|s| s != id);
                        }
                    }
                    Some(Ok(TungMsg::Close(_))) | Some(Err(_)) | None => break,
                    _ => {}
                }
            }
        }
        return;
    }

    let raw_req = read_http_head(&mut stream).await;
    let base_path = path.split('?').next().unwrap_or(&path);
    let snap = {
        let g = state.lock().unwrap();
        (g.mr_sha.clone(), g.diff_body.clone(), g.discussions.clone(), g.pipelines.clone(), g.jobs.clone(), g.trace_body.clone())
    };
    let (mr_sha, diff_body, discussions, pipelines, jobs, trace_body) = snap;

    if base_path == "/api/v4/version" {
        send_json(&mut stream, &json!({ "version": "18.6.0-ee", "revision": "rev1" })).await;
    } else if base_path == "/api/v4/projects/101/merge_requests/53" {
        send_json(&mut stream, &json!({
            "id": 500, "iid": 53, "title": "feat: realtime MR", "state": "opened",
            "source_branch": "feat/rt", "target_branch": "main",
            "web_url": "https://gitlab.example.com/acme/demo/-/merge_requests/53",
            "merge_status": "can_be_merged", "detailed_merge_status": "mergeable",
            "has_conflicts": false, "blocking_discussions_resolved": true,
            "should_remove_source_branch": false, "squash": false,
            "sha": mr_sha,
            "diff_refs": { "base_sha": "base0000", "start_sha": "base0000", "head_sha": mr_sha },
            "user": { "can_merge": true }
        })).await;
    } else if base_path == "/api/v4/projects/101/merge_requests/53/discussions" {
        send_json(&mut stream, &Value::Array(discussions)).await;
    } else if base_path == "/api/v4/projects/101/merge_requests/53/diffs" {
        send_json(&mut stream, &json!([{
            "old_path": "src/main.rs", "new_path": "src/main.rs",
            "diff": diff_body, "new_file": false, "renamed_file": false, "deleted_file": false
        }])).await;
    } else if base_path == "/api/v4/projects/101/merge_requests/53/approvals" {
        send_json(&mut stream, &json!({ "approved": false, "approvals_required": 1, "approvals_left": 1, "approved_by": [], "user_can_approve": true })).await;
    } else if base_path.starts_with("/api/v4/projects/101/merge_requests/53/") {
        send_json(&mut stream, &json!([])).await;
    } else if base_path == "/api/graphql" {
        send_json(&mut stream, &json!({ "data": { "project": { "mergeRequest": { "conflicts": false, "detailedMergeStatus": "MERGEABLE", "mergeabilityChecks": [] } } } })).await;
    } else if base_path == "/api/v4/projects/101/pipelines" {
        send_json(&mut stream, &Value::Array(pipelines)).await;
    } else if base_path.ends_with("/jobs") {
        send_json(&mut stream, &Value::Array(jobs)).await;
    } else if base_path.ends_with("/bridges") {
        send_json(&mut stream, &json!([])).await;
    } else if base_path.ends_with("/test_report_summary") {
        send_json(&mut stream, &json!({ "total": { "count": 0, "success": 0, "failed": 0, "skipped": 0, "error": 0, "time": 0.0 }, "test_suites": [] })).await;
    } else if base_path.ends_with("/trace") {
        let offset = raw_req
            .lines()
            .find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=")?.split('-').next()?.parse::<usize>().ok())
            .unwrap_or(0);
        let bytes = trace_body.as_bytes();
        let slice = bytes.get(offset..).unwrap_or(b"");
        let resp = if slice.is_empty() && offset > 0 {
            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
        } else {
            let end = offset + slice.len().saturating_sub(1);
            format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {offset}-{end}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                bytes.len(),
                slice.len(),
                String::from_utf8_lossy(slice)
            )
        };
        let _ = stream.write_all(resp.as_bytes()).await;
        let _ = stream.shutdown().await;
    } else if base_path.contains("/pipelines/") {
        send_json(&mut stream, &json!({ "id": 2002, "iid": 21, "status": "running", "ref": "main", "sha": "bbbb", "web_url": "https://gitlab.example.com/acme/demo/-/pipelines/2002" })).await;
    } else {
        send_json(&mut stream, &json!([])).await;
    }
}

fn fast_rt_config() -> RealtimeConfig {
    RealtimeConfig {
        ping_timeout: Duration::from_secs(2),
        upgrade_probe_interval: Duration::from_secs(600),
        manual_probe_cooldown: Duration::ZERO,
        anti_flap_cooldown: Duration::ZERO,
        healthy_reset_window: Duration::from_millis(100),
        base_backoff: Duration::from_millis(40),
        max_backoff: Duration::from_millis(120),
        max_frames_per_sec: 200,
    }
}

fn sample_project() -> Project {
    Project {
        id: 101,
        name: "demo".into(),
        path_with_namespace: "acme/demo".into(),
        default_branch: Some("main".into()),
        web_url: "https://gitlab.example.com/acme/demo".into(),
        last_activity_at: Some("2026-12-01T00:00:00Z".into()),
        star_count: 1,
        avatar_url: None,
    }
}

fn mount_shell(
    cx: &mut TestAppContext,
    hosts: Vec<HostAuth>,
) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<AppShell>) {
    cx.background_executor.allow_parking();
    cx.update(init_app);
    cx.update(|cx| {
        let active = hosts.first().cloned();
        let state = cx.new(|_| {
            let mut st = AppState::from_parts(hosts, active, vec![sample_project()], Prefs::default(), "Ready");
            st.current_user = Some(User { id: 7, username: "alice".into(), name: "Alice Dev".into(), avatar_url: None });
            st
        });
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1400.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open headless shell")
    })
}

fn wait_gpui<F: FnMut(&mut TestAppContext) -> bool>(
    cx: &mut TestAppContext,
    timeout: Duration,
    mut pred: F,
) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        cx.run_until_parked();
        if pred(cx) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
        cx.background_executor.advance_clock(Duration::from_millis(50));
    }
    cx.run_until_parked();
    pred(cx)
}

// Scenario #15: Preferences toggle ON <-> OFF, reset_ui_defaults() preservation & hidden chrome.
#[gpui_kit::test]
fn preferences_toggle_reset_preservation_and_hidden_chrome(cx: &mut TestAppContext) {
    let srv = MockGitLabServer::start();
    let (window, shell) = mount_shell(cx, vec![srv.host_auth()]);

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        state.update(cx, |s, cx| {
            s.set_offline_mode(false, cx);
            s.set_screen(Screen::Preferences, cx);
        });
        assert!(state.read(cx).realtime.is_some());
        win.render_frame(cx);
        assert!(win.find("pref-realtime-card").visible());

        // Turn OFF real-time updates via Switch toggle
        win.click("pref-realtime-controls", cx);
        win.render_frame(cx);
        assert!(!state.read(cx).prefs.realtime_updates());
        assert!(state.read(cx).realtime.is_none());

        // Reset UI defaults must preserve realtime_updates = false opt-out
        win.click("pref-reset-all", cx);
        win.render_frame(cx);
        assert!(!state.read(cx).prefs.realtime_updates());
        assert!(state.read(cx).realtime.is_none());

        // Turn ON real-time updates -> restarts clean hub
        win.click("pref-realtime-controls", cx);
        win.render_frame(cx);
        assert!(state.read(cx).prefs.realtime_updates());
        assert!(state.read(cx).realtime.is_some());

        // Hidden chrome invariant: status never exposes WS/Polling badges
        let status = state.read(cx).status.to_ascii_lowercase();
        assert!(!status.contains("websocket") && !status.contains("polling"));
    })
    .unwrap();
}

// Scenario #16: Tab/screen, breadcrumb back_to_list, open_add_account & host switch teardown.
#[gpui_kit::test]
fn tab_screen_breadcrumb_add_account_and_host_isolation(cx: &mut TestAppContext) {
    let srv = MockGitLabServer::start();
    let host2 = HostAuth {
        hostname: "code.internal.test".into(),
        api_host: "code.internal.test".into(),
        api_protocol: "https".into(),
        token: TEST_TOKEN.into(),
        user: Some("bob".into()),
    };
    let (window, shell) = mount_shell(cx, vec![srv.host_auth(), host2]);

    let (state, mrs, pipes) = cx
        .update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();
            let proj = state.read(cx).projects[0].clone();
            state.update(cx, |s, cx| {
                s.set_offline_mode(false, cx);
                s.attach_realtime_hub_with_config(fast_rt_config(), cx);
                s.select_project_on_screen(proj, Screen::MergeRequests, cx);
            });
            let mrs = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
            let pipes = shell.update(cx, |s, cx| s.ensure_pipelines_view(win, cx));
            (state, mrs, pipes)
        })
        .unwrap();

    // Open MR #53 -> acquires MR Detail leases (>= 5)
    cx.update_window(window, |_, _, cx| {
        mrs.update(cx, |v, cx| v.open_mr_by_iid(53, cx));
    })
    .unwrap();
    assert!(wait_gpui(cx, Duration::from_secs(3), |cx| {
        mrs.read_with(cx, |v, _| v.selected_iid() == Some(53) && v.active_realtime_lease_count() >= 5)
    }));

    // Breadcrumb back_to_list drops MR Detail leases cleanly (down to list lease = 1)
    cx.update_window(window, |_, _, cx| {
        mrs.update(cx, |v, cx| v.back_to_list(cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(mrs.read_with(cx, |v, _| v.active_realtime_lease_count()), 1);

    // Switching screen to Pipelines drops all MR leases & pollers and acquires Pipelines leases
    cx.update_window(window, |_, _, cx| {
        state.update(cx, |s, cx| s.set_screen(Screen::Pipelines, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(mrs.read_with(cx, |v, _| v.active_realtime_lease_count()), 0);
    assert!(!mrs.read_with(cx, |v, _| v.has_active_pollers()));
    assert!(pipes.read_with(cx, |v, _| v.active_realtime_lease_count() >= 1));

    // Hiding tab drops Pipelines leases & pollers
    cx.update_window(window, |_, _, cx| {
        state.update(cx, |s, cx| { s.open_new_tab(cx); });
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(pipes.read_with(cx, |v, _| v.active_realtime_lease_count()), 0);
    assert!(!pipes.read_with(cx, |v, _| v.has_active_pollers()));

    // open_add_account drops hub; cancel_add_account restores it; select_host & sign_out isolate hub
    cx.update_window(window, |_, _, cx| {
        state.update(cx, |s, cx| s.open_add_account(cx));
        assert!(state.read(cx).realtime.is_none());
        state.update(cx, |s, cx| s.cancel_add_account(cx));
        assert!(state.read(cx).realtime.is_some());

        let old_epoch = state.read(cx).host_epoch;
        state.update(cx, |s, cx| s.select_host("code.internal.test", cx));
        let new_epoch = state.read(cx).host_epoch;
        assert_ne!(old_epoch, new_epoch);
        assert_eq!(state.read(cx).realtime.as_ref().map(|h| h.host_epoch()), Some(new_epoch));

        state.update(cx, |s, cx| s.sign_out(false, cx));
        assert!(state.read(cx).realtime.is_none());
    })
    .unwrap();
}

// Scenario #17: MR Detail live discussion/diff updates protect drafts, dedup, inline diff & checkboxes.
#[gpui_kit::test]
fn mr_detail_live_updates_protect_drafts_inline_diff_and_checkboxes(cx: &mut TestAppContext) {
    let srv = MockGitLabServer::start();
    let (window, shell) = mount_shell(cx, vec![srv.host_auth()]);

    let (state, mrs) = cx
        .update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();
            let proj = state.read(cx).projects[0].clone();
            state.update(cx, |s, cx| {
                s.set_offline_mode(false, cx);
                s.attach_realtime_hub_with_config(fast_rt_config(), cx);
                s.select_project_on_screen(proj, Screen::MergeRequests, cx);
                let tid = s.active_tab_id;
                s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_MAINTAINER, false), cx);
            });
            let mrs = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
            mrs.update(cx, |v, cx| v.open_mr_by_iid(53, cx));
            (state, mrs)
        })
        .unwrap();

    // Wait for initial MR #53 load & NotesChannel + MrDiffGenerated subscriptions confirmed
    assert!(wait_gpui(cx, Duration::from_secs(3), |cx| {
        let ready_view = mrs.read_with(cx, |v, _| v.selected_iid() == Some(53) && v.discussions().len() == 1 && !v.raw_diffs().is_empty());
        let ready_ws = state.read_with(cx, |s, _| {
            s.realtime.as_ref().is_some_and(|h| {
                h.is_topic_live(&RealtimeTopic::NoteableNotes { project_id: 101, noteable_type: "merge_request", noteable_id: 500 })
                    && h.is_topic_live(&RealtimeTopic::MrDiffGenerated { mr_id: 500 })
            })
        });
        ready_view && ready_ws
    }));

    // Toggle merge checkboxes, write unsent drafts, and open inline diff composer
    cx.update_window(window, |_, win, cx| {
        win.render_frame(cx);
        win.click("mr-opt-del-branch", cx);
        win.click("mr-opt-squash", cx);
        mrs.update(cx, |v, cx| {
            v.set_fixture_comment_draft("my comment draft", win, cx);
            v.open_inline_composer(DiffLinePosition::new("src/main.rs", DiffSide::Modified, 2), win, cx);
            v.set_fixture_reply_and_inline_drafts("my reply draft", "my inline draft", win, cx);
        });
        assert!(mrs.read(cx).remove_source_branch());
        assert!(mrs.read(cx).squash_commits());
    })
    .unwrap();

    // Mutate mock server: add disc-2 + new SHA & diff body (keeping squash/remove_source_branch false on server)
    {
        let mut g = srv.state.lock().unwrap();
        g.mr_sha = "sha22222222".into();
        g.diff_body = "@@ -1,1 +1,2 @@\n fn main() {}\n+let a = 2;\n".into();
        g.discussions.push(json!({
            "id": "disc-2",
            "individual_note": false,
            "notes": [{
                "id": 202,
                "body": "Live pushed review note",
                "author": { "id": 8, "username": "bob", "name": "Bob" },
                "system": false,
                "resolvable": true,
                "resolved": false
            }]
        }));
    }
    let _ = srv.cmd_tx.send(WsCmd::Push {
        substr: "NotesChannel".into(),
        payload: json!({ "event": "updated" }),
    });
    let _ = srv.cmd_tx.send(WsCmd::Push {
        substr: "mergeRequestDiffGenerated".into(),
        payload: json!({ "result": { "data": { "mergeRequestDiffGenerated": { "id": "gid://gitlab/MergeRequest/500" } } } }),
    });

    // Wait for debounced live refresh (350ms GPUI timer) to apply
    assert!(wait_gpui(cx, Duration::from_secs(3), |cx| {
        mrs.read_with(cx, |v, _| v.discussions().len() == 2 && v.diff_reload_pending())
    }));

    // Verify ALL UX & Draft-Safety invariants held!
    cx.update_window(window, |_, _, cx| {
        let v = mrs.read(cx);
        assert_eq!(v.discussions().len(), 2);
        assert_eq!(v.draft_texts(cx), ("my comment draft".into(), "my reply draft".into(), "my inline draft".into()));
        assert!(v.remove_source_branch(), "live DETAIL must not overwrite user remove_source_branch toggle");
        assert!(v.squash_commits(), "live DETAIL must not overwrite user squash_commits toggle");
        assert!(v.diff_reload_pending(), "must defer diff swap while inline composer is open");
        assert!(v.raw_diffs()[0].diff.contains("let a = 1;"), "raw_diffs must not change under open inline composer");
        assert_eq!(
            v.selected_mr().and_then(|m| m.diff_refs.as_ref()).and_then(|r| r.head_sha.as_deref()),
            Some("sha11111111"),
            "diff_refs.head_sha must stay synced with raw_diffs while inline composer is open"
        );
    })
    .unwrap();

    // Closing inline composer applies deferred diff + diff_refs update atomically
    cx.update_window(window, |_, _, cx| {
        mrs.update(cx, |v, cx| v.cancel_inline_composer(cx));
    })
    .unwrap();
    assert!(wait_gpui(cx, Duration::from_secs(3), |cx| {
        mrs.read_with(cx, |v, _| {
            !v.diff_reload_pending()
                && v.raw_diffs()[0].diff.contains("let a = 2;")
                && v.selected_mr().and_then(|m| m.diff_refs.as_ref()).and_then(|r| r.head_sha.as_deref()) == Some("sha22222222")
        })
    }));
}

// Scenario #18: Pipelines idle-poll suppression, degrade wake-up & uppercase job-log stop.
#[gpui_kit::test]
fn pipelines_idle_poll_suppression_degrade_wakeup_and_uppercase_job_log_stop(cx: &mut TestAppContext) {
    let srv = MockGitLabServer::start();
    let (window, shell) = mount_shell(cx, vec![srv.host_auth()]);

    let (state, pipes) = cx
        .update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();
            let proj = state.read(cx).projects[0].clone();
            state.update(cx, |s, cx| {
                s.set_offline_mode(false, cx);
                s.attach_realtime_hub_with_config(fast_rt_config(), cx);
                s.select_project_on_screen(proj, Screen::Pipelines, cx);
            });
            let pipes = shell.update(cx, |s, cx| s.ensure_pipelines_view(win, cx));
            (state, pipes)
        })
        .unwrap();

    // Idle pipeline + confirmed Tier 1 WS -> ci_poll_task = None (0 req/s idle!)
    assert!(wait_gpui(cx, Duration::from_secs(3), |cx| {
        let live = state.read_with(cx, |s, _| {
            s.realtime.as_ref().is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiPipelineStatuses { project_id: 101 }))
        });
        live && !pipes.read_with(cx, |v, _| v.has_active_pollers())
    }));

    // Degrade WS -> immediately wakes adaptive polling (not stuck on zombie task!)
    let _ = srv.cmd_tx.send(WsCmd::DisconnectNoReconnect);
    assert!(wait_gpui(cx, Duration::from_secs(3), |cx| {
        pipes.read_with(cx, |v, _| v.has_active_pollers())
    }));

    // Re-probe WS + open running pipeline #2002 and live job #12
    {
        let mut g = srv.state.lock().unwrap();
        g.pipelines.push(json!({
            "id": 2002, "iid": 21, "status": "running", "ref": "main",
            "sha": "bbbb1111", "web_url": "https://gitlab.example.com/acme/demo/-/pipelines/2002"
        }));
    }
    cx.update_window(window, |_, _, cx| {
        state.read(cx).trigger_realtime_upgrade_probe();
        pipes.update(cx, |v, cx| v.load_pipelines(cx));
    })
    .unwrap();
    assert!(wait_gpui(cx, Duration::from_secs(3), |cx| {
        state.read_with(cx, |s, _| {
            s.realtime.as_ref().is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiPipelineStatuses { project_id: 101 }))
        })
    }));

    let pipe_2002 = gitlab_for_mac::gitlab::Pipeline {
        id: 2002, iid: Some(21), status: "running".into(), git_ref: "main".into(),
        sha: "bbbb1111".into(), web_url: "https://gitlab.example.com/acme/demo/-/pipelines/2002".into(),
        created_at: None, updated_at: None, source: Some("push".into()),
    };
    let job_12 = gitlab_for_mac::gitlab::Job {
        id: 12, name: "unit-test".into(), status: "running".into(), stage: "test".into(),
        web_url: "https://gitlab.example.com/acme/demo/-/jobs/12".into(),
        duration: None, started_at: None, finished_at: None, allow_failure: Some(false),
    };
    cx.update_window(window, |_, _, cx| {
        pipes.update(cx, |v, cx| {
            v.select_pipeline(pipe_2002, cx);
            v.select_job(job_12, cx);
        });
    })
    .unwrap();
    assert!(wait_gpui(cx, Duration::from_secs(3), |cx| {
        let job_live_ws = state.read_with(cx, |s, _| {
            s.realtime.as_ref().is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiJobStatus { job_id: 12 }))
        });
        job_live_ws && pipes.read_with(cx, |v, _| v.log_line_count() >= 1)
    }));

    // Push uppercase "RUNNING" -> normalizes to "running" and keeps streaming alive
    let _ = srv.cmd_tx.send(WsCmd::Push {
        substr: "ciJobStatusUpdated".into(),
        payload: json!({ "result": { "data": { "ciJobStatusUpdated": { "id": "gid://gitlab/Ci::Build/12", "status": "RUNNING" } } } }),
    });
    assert!(wait_gpui(cx, Duration::from_secs(2), |cx| {
        pipes.read_with(cx, |v, _| v.selected_job_status() == Some("running"))
    }));
    assert!(state.read_with(cx, |s, _| s.active_tab().summary.following_log));

    // Append final trace bytes + push uppercase "SUCCESS" -> flushes final log, stops follow, drops job lease
    {
        let mut g = srv.state.lock().unwrap();
        g.trace_body = "line 1\nline 2 final\n".into();
        g.jobs[0]["status"] = json!("success");
    }
    let _ = srv.cmd_tx.send(WsCmd::Push {
        substr: "ciJobStatusUpdated".into(),
        payload: json!({ "result": { "data": { "ciJobStatusUpdated": { "id": "gid://gitlab/Ci::Build/12", "status": "SUCCESS" } } } }),
    });
    assert!(wait_gpui(cx, Duration::from_secs(3), |cx| {
        pipes.read_with(cx, |v, _| v.selected_job_status() == Some("success") && v.log_line_count() >= 2)
    }));
    assert!(!state.read_with(cx, |s, _| s.active_tab().summary.following_log));
    assert!(wait_gpui(cx, Duration::from_secs(2), |cx| {
        !state.read_with(cx, |s, _| {
            s.realtime.as_ref().is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiJobStatus { job_id: 12 }))
        })
    }));
}
