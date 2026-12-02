use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use gpui_kit::{
    px, size, test::TestWindowExt as _, AnyWindowHandle, AppContext as _, Bounds, Entity,
    TestAppContext, WindowBounds, WindowOptions,
};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::Message as TungMsg;

use gitlab_for_mac::config::HostAuth;
use gitlab_for_mac::gitlab::realtime::{RealtimeConfig, RealtimeTopic};
use gitlab_for_mac::gitlab::{
    Project, ProjectPermissions, RepoBlob, RepoBlobKind, User, ACCESS_MAINTAINER,
};
use gitlab_for_mac::gpui_app::{
    init_app,
    repo_cache::RepoCache,
    shell::AppShell,
    state::{AppState, ScreenCommand},
};
use gitlab_for_mac::nav::Screen;
use gitlab_for_mac::prefs::Prefs;
use gitlab_for_mac::runtime::runtime_handle;

const TEST_TOKEN: &str = "aaaaaaaaaaaa";

#[derive(Clone)]
struct WsPush {
    substr: String,
    payload: Value,
}

struct Mock19State {
    mr_title: String,
    mr_open_total: u32,
    todos_total: u32,
    tree_entries: Vec<Value>,
    issues: Vec<Value>,
    schedules: Vec<Value>,
    jobs: Vec<Value>,
    cmd_tx: broadcast::Sender<WsPush>,
}

struct Mock19Server {
    addr: SocketAddr,
    state: Arc<Mutex<Mock19State>>,
    cmd_tx: broadcast::Sender<WsPush>,
    _task: tokio::task::JoinHandle<()>,
}

impl Drop for Mock19Server {
    fn drop(&mut self) { self._task.abort(); }
}

impl Mock19Server {
    fn start() -> Self {
        let rt = runtime_handle();
        rt.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let (cmd_tx, _) = broadcast::channel(64);
            let state = Arc::new(Mutex::new(Mock19State {
                mr_title: "Initial MR Title".into(),
                mr_open_total: 1,
                todos_total: 1,
                tree_entries: vec![json!({"id":"blob-keep","name":"README.md","type":"blob","path":"README.md","mode":"100644"})],
                issues: vec![json!({"id":9001,"iid":5,"title":"Open issue","state":"opened","description":"init","web_url":"https://gitlab.example.com/acme/demo/-/issues/5"})],
                schedules: vec![json!({"id":50,"description":"Nightly","ref":"main","cron":"0 0 * * *","active":true})],
                jobs: vec![json!({"id":801,"name":"unit","stage":"test","status":"running","web_url":"https://gitlab.example.com/acme/demo/-/jobs/801"})],
                cmd_tx: cmd_tx.clone(),
            }));
            let st_bg = Arc::clone(&state);
            let task = tokio::spawn(async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let st_conn = Arc::clone(&st_bg);
                    tokio::spawn(async move { handle_conn(stream, st_conn).await; });
                }
            });
            Self { addr, state, cmd_tx, _task: task }
        })
    }

    fn push(&self, substr: &str, payload: Value) {
        let _ = self.cmd_tx.send(WsPush { substr: substr.into(), payload });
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
            let mut parts = head.lines().next()?.split_whitespace();
            return Some((parts.next()?.to_owned(), parts.next()?.to_owned()));
        }
        if Instant::now() >= deadline { return None; }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn read_http_req(stream: &mut TcpStream) -> String {
    let mut buf = vec![0u8; 8192];
    let mut total = 0;
    while total < buf.len() {
        let Ok(n) = stream.read(&mut buf[total..]).await else { break };
        if n == 0 { break; }
        total += n;
        if let Some(pos) = buf[..total].windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..pos]);
            let cl: usize = head.lines().find_map(|l| {
                let (k, v) = l.split_once(':')?;
                k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse().ok()).flatten()
            }).unwrap_or(0);
            if total >= pos + 4 + cl { break; }
        }
    }
    String::from_utf8_lossy(&buf[..total]).into_owned()
}

async fn handle_conn(mut stream: TcpStream, state: Arc<Mutex<Mock19State>>) {
    let Some((_method, path)) = peek_path(&stream).await else { return };
    if path.ends_with("/-/cable") {
        handle_ws(stream, state).await;
        return;
    }
    let raw = read_http_req(&mut stream).await;
    let body_req = raw.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
    let (body, extra_hdr) = route_http(&path, body_req, &state);
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n{extra_hdr}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(), body
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.shutdown().await;
}

fn route_http(path: &str, body_req: &str, state: &Arc<Mutex<Mock19State>>) -> (String, String) {
    let st = state.lock().unwrap();
    if path.starts_with("/api/graphql") {
        if body_req.contains("namespace(fullPath:") {
            return (json!({"data":{"namespace":{"id":"gid://gitlab/Namespaces::ProjectNamespace/77"}}}).to_string(), String::new());
        }
        if body_req.contains("stages") {
            return (json!({"data":{"project":{"pipeline":{"stages":{"nodes":[{"id":"gid://gitlab/Ci::Stage/301"}]}}}}}).to_string(), String::new());
        }
        return (json!({"data":{"project":{"mergeRequest":{"conflicts":false,"detailedMergeStatus":"mergeable","mergeabilityChecks":[]}}}}).to_string(), String::new());
    }
    if path.starts_with("/api/v4/version") {
        (json!({"version": "19.6.2-ee", "revision": "rev196"}).to_string(), String::new())
    } else if path.contains("/todos") {
        ("[]".into(), format!("X-Total: {}\r\n", st.todos_total))
    } else if path.contains("/repository/tree") {
        (Value::Array(st.tree_entries.clone()).to_string(), String::new())
    } else if path.contains("/merge_requests/53/discussions") || path.contains("/merge_requests/53/diffs")
        || path.contains("/merge_requests/53/commits") || path.contains("/merge_requests/53/pipelines")
    {
        ("[]".into(), String::new())
    } else if path.contains("/merge_requests/53/approvals") {
        (json!({"approvals_required":0,"approvals_left":0,"approved_by":[]}).to_string(), String::new())
    } else if path.contains("/merge_requests/53") {
        (json!({
            "id": 500, "iid": 53, "title": st.mr_title, "state": "opened",
            "source_branch": "feat/rt", "target_branch": "main",
            "web_url": "https://gitlab.example.com/acme/demo/-/merge_requests/53",
            "merge_status": "can_be_merged", "detailed_merge_status": "mergeable",
            "sha": "sha11111", "user": { "can_merge": true }
        }).to_string(), String::new())
    } else if path.contains("/merge_requests") {
        (json!([{
            "id": 500, "iid": 53, "title": st.mr_title, "state": "opened",
            "source_branch": "feat/rt", "target_branch": "main",
            "web_url": "https://gitlab.example.com/acme/demo/-/merge_requests/53",
            "sha": "sha11111"
        }]).to_string(), format!("X-Total: {}\r\n", st.mr_open_total))
    } else if path.contains("/issues/5/notes") {
        ("[]".into(), String::new())
    } else if path.contains("/issues/5") {
        (st.issues[0].to_string(), String::new())
    } else if path.contains("/issues") {
        (Value::Array(st.issues.clone()).to_string(), format!("X-Total: {}\r\n", st.issues.len()))
    } else if path.contains("/pipeline_schedules") {
        (Value::Array(st.schedules.clone()).to_string(), String::new())
    } else if path.contains("/pipelines/700/jobs") {
        (Value::Array(st.jobs.clone()).to_string(), String::new())
    } else if path.contains("/pipelines/700/bridges") {
        ("[]".into(), String::new())
    } else if path.contains("/pipelines/700/test_report_summary") {
        (json!({"total":{"count":0,"failed":0,"skipped":0,"error":0}}).to_string(), String::new())
    } else if path.contains("/pipelines/700") {
        (json!({"id":700,"iid":7,"status":"running","ref":"main","sha":"sha11111","web_url":"https://gitlab.example.com/acme/demo/-/pipelines/700"}).to_string(), String::new())
    } else if path.contains("/pipelines") {
        (json!([{"id":700,"iid":7,"status":"running","ref":"main","sha":"sha11111","web_url":"https://gitlab.example.com/acme/demo/-/pipelines/700"}]).to_string(), String::new())
    } else if path.contains("/projects/10") {
        (json!({"id":10,"name":"demo","path_with_namespace":"acme/demo","default_branch":"main","web_url":"https://gitlab.example.com/acme/demo","permissions":{"project_access":{"access_level":40}}}).to_string(), String::new())
    } else {
        ("[]".into(), String::new())
    }
}

async fn handle_ws(stream: TcpStream, state: Arc<Mutex<Mock19State>>) {
    #[allow(clippy::result_large_err)]
    let cb = |req: &Request, mut resp: Response| -> Result<Response, ErrorResponse> {
        if let Some(p) = req.headers().get("sec-websocket-protocol") {
            resp.headers_mut().insert("sec-websocket-protocol", p.clone());
        }
        Ok(resp)
    };
    let Ok(mut ws) = tokio_tungstenite::accept_hdr_async(stream, cb).await else { return };
    let _ = ws.send(TungMsg::Text(r#"{"type":"welcome"}"#.into())).await;
    let mut cmd_rx = state.lock().unwrap().cmd_tx.subscribe();
    let mut subs: Vec<String> = Vec::new();
    let mut ping = tokio::time::interval(Duration::from_millis(80));
    loop {
        tokio::select! {
            _ = ping.tick() => { if ws.send(TungMsg::Text(r#"{"type":"ping","message":1}"#.into())).await.is_err() { break; } }
            msg = ws.next() => {
                let Some(Ok(TungMsg::Text(txt))) = msg else { break };
                let Ok(v) = serde_json::from_str::<Value>(txt.as_str()) else { continue };
                let Some(id) = v.get("identifier").and_then(Value::as_str) else { continue };
                match v.get("command").and_then(Value::as_str) {
                    Some("subscribe") => {
                        subs.push(id.to_owned());
                        let _ = ws.send(TungMsg::Text(json!({"type":"confirm_subscription","identifier":id}).to_string().into())).await;
                    }
                    Some("unsubscribe") => subs.retain(|s| s != id),
                    _ => {}
                }
            }
            cmd = cmd_rx.recv() => {
                let Ok(WsPush { substr, payload }) = cmd else { continue };
                for id in subs.iter().filter(|s| s.contains(&substr)) {
                    let _ = ws.send(TungMsg::Text(json!({"identifier": id, "message": payload}).to_string().into())).await;
                }
            }
        }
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

fn mount_shell(server: &Mock19Server, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppShell>, Entity<AppState>) {
    cx.background_executor.allow_parking();
    cx.update(init_app);
    let host = HostAuth {
        hostname: format!("127.0.0.1:{}", server.addr.port()),
        api_host: format!("127.0.0.1:{}", server.addr.port()),
        api_protocol: "http".into(),
        token: TEST_TOKEN.into(),
        user: Some("alice".into()),
    };
    let project = Project {
        id: 10, name: "demo".into(), path_with_namespace: "acme/demo".into(),
        default_branch: Some("main".into()), web_url: "https://gitlab.example.com/acme/demo".into(),
        last_activity_at: None, star_count: 1, avatar_url: None,
    };
    let (window, shell) = cx.update(|cx| {
        let state = cx.new(|_| {
            let mut s = AppState::from_parts(vec![host.clone()], Some(host), vec![project.clone()], Prefs::default(), "Ready");
            s.current_user = Some(User { id: 7, username: "alice".into(), name: "Alice".into(), avatar_url: None });
            s
        });
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1400.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        ).expect("open headless shell")
    });
    let state = cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        state.update(cx, |s, cx| {
            s.set_offline_mode(false, cx);
            s.attach_realtime_hub_with_config(fast_rt_config(), cx);
            s.select_project_on_screen(project, Screen::Repository, cx);
            let tid = s.active_tab_id;
            s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_MAINTAINER, false), cx);
        });
        state
    }).unwrap();
    (window, shell, state)
}

fn spin_until(cx: &mut TestAppContext, timeout: Duration, mut pred: impl FnMut(&mut TestAppContext) -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        cx.run_until_parked();
        if pred(cx) { return true; }
        std::thread::sleep(Duration::from_millis(20));
        cx.background_executor.advance_clock(Duration::from_millis(50));
    }
    cx.run_until_parked();
    pred(cx)
}

#[gpui_kit::test]
fn full_21_topic_realtime_repo_mr_work_items_schedules_stages_and_user_mr(cx: &mut TestAppContext) {
    let server = Mock19Server::start();
    let (window, shell, state) = mount_shell(&server, cx);

    // 1. Global UserMergeRequest lease is live and updates topbar/tab open MR counts.
    assert!(state.read_with(cx, |s, _| s.has_user_realtime_lease()));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        state.read_with(cx, |s, _| s.realtime.as_ref().is_some_and(|h| h.is_topic_live(&RealtimeTopic::UserMergeRequest { user_id: 7 })))
    }));
    server.state.lock().unwrap().mr_open_total = 4;
    server.push("userMergeRequestUpdated", json!({"result":{"data":{"userMergeRequestUpdated":{"id":"gid://gitlab/MergeRequest/500"}}}}));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        state.read_with(cx, |s, _| s.active_tab().counts.open_mrs == Some(4))
    }));

    // 2. Repository WS refreshes tree on new pipeline while keeping immutable SHA blobs cached.
    let repo = cx.update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_repo_view(w, cx))).unwrap();
    let origin = state.read_with(cx, |s, _| s.gitlab.as_ref().unwrap().origin().ascii_serialization());
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        repo.read_with(cx, |v, _| v.root_entry_names() == vec!["README.md".to_string()] && v.active_realtime_lease_count() == 1)
    }));
    cx.update(|cx| {
        let cache = cx.global::<RepoCache>().clone();
        cache.insert_blob(cache.generation(), &origin, 10, "blob-keep", RepoBlob {
            sha: Some("blob-keep".into()), size_bytes: 2, kind: RepoBlobKind::Text("ok".into()),
        });
    });
    server.state.lock().unwrap().tree_entries.push(json!({"id":"blob-new","name":"main.rs","type":"blob","path":"main.rs","mode":"100644"}));
    server.push("ciPipelineStatusesUpdated", json!({"result":{"data":{"ciPipelineStatusesUpdated":{"id":"gid://gitlab/Ci::Pipeline/901","status":"RUNNING"}}}}));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        repo.read_with(cx, |v, _| v.root_entry_names().contains(&"main.rs".to_string()))
    }));
    cx.update(|cx| assert!(cx.global::<RepoCache>().get_blob(&origin, 10, "blob-keep").is_some()));

    // 3. MR Detail: IssuableTitle, IssuableTodo (topbar To-Do), and 1:1 Creating Pipeline widget.
    state.update(cx, |s, cx| s.set_screen(Screen::MergeRequests, cx));
    let mrs = cx.update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_mrs_view(w, cx))).unwrap();
    assert_eq!(repo.read_with(cx, |v, _| v.active_realtime_lease_count()), 0);
    cx.update_window(window, |_, _, cx| mrs.update(cx, |v, cx| v.open_mr_by_iid(53, cx))).unwrap();
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        mrs.read_with(cx, |v, _| v.selected_iid() == Some(53) && v.active_realtime_lease_count() >= 12)
            && state.read_with(cx, |s, _| s.realtime.as_ref().is_some_and(|h| {
                h.is_topic_live(&RealtimeTopic::CiPipelineCreationRequests { mr_id: 500 })
                    && h.is_topic_live(&RealtimeTopic::IssuableTitle { issuable_type: "merge_request", issuable_id: 500 })
                    && h.is_topic_live(&RealtimeTopic::IssuableTodo { issuable_type: "merge_request", issuable_id: 500 })
            }))
    }));
    cx.update_window(window, |_, w, cx| mrs.update(cx, |v, cx| v.set_fixture_comment_draft("Draft stays", w, cx))).unwrap();
    {
        let mut st = server.state.lock().unwrap();
        st.mr_title = "Updated Realtime Title".into();
        st.todos_total = 3;
    }
    server.push("issuableTitleUpdated", json!({"result":{"data":{"issuableTitleUpdated":{"id":"gid://gitlab/MergeRequest/500"}}}}));
    server.push("issuableTodoUpdated", json!({"result":{"data":{"issuableTodoUpdated":{"id":"gid://gitlab/MergeRequest/500"}}}}));
    server.push("mrPipelineCreationRequestUpdated", json!({"result":{"data":{"ciPipelineCreationRequestsUpdated":{
        "id":"gid://gitlab/MergeRequest/500","pipelineCreationRequests":[{"id":"r1","status":"IN_PROGRESS","pipelineId":null}]
    }}}}));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        mrs.read_with(cx, |v, _| v.is_pipeline_creating() && v.selected_mr().is_some_and(|m| m.title == "Updated Realtime Title"))
            && state.read_with(cx, |s, _| s.todos_count == Some(3))
    }));
    cx.update_window(window, |_, win, cx| {
        win.render_frame(cx);
        assert!(win.find("mr-widget-pipeline-creating").visible());
    }).unwrap();
    assert_eq!(mrs.read_with(cx, |v, cx| v.draft_texts(cx).0), "Draft stays");
    server.push("mrPipelineCreationRequestUpdated", json!({"result":{"data":{"ciPipelineCreationRequestsUpdated":{
        "id":"gid://gitlab/MergeRequest/500","pipelineCreationRequests":[{"id":"r1","status":"SUCCEEDED","pipelineId":"gid://gitlab/Ci::Pipeline/700"}]
    }}}}));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| mrs.read_with(cx, |v, _| !v.is_pipeline_creating())));

    // 4. Work Items List (NamespaceWorkItemChanges) + Issue Detail (WorkItemUpdated preserving draft).
    state.update(cx, |s, cx| s.set_screen(Screen::Issues, cx));
    let issues = cx.update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_issues_view(w, cx))).unwrap();
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        issues.read_with(cx, |v, _| v.issues_count() == 1)
            && state.read_with(cx, |s, _| s.realtime.as_ref().is_some_and(|h| {
                h.is_topic_live(&RealtimeTopic::NamespaceWorkItemChanges {
                    namespace_gid: "gid://gitlab/Namespaces::ProjectNamespace/77".into(),
                })
            }))
    }));
    server.state.lock().unwrap().issues.push(json!({"id":9002,"iid":6,"title":"New live issue","state":"opened","web_url":"https://gitlab.example.com/acme/demo/-/issues/6"}));
    server.push("namespaceWorkItemChanges", json!({"result":{"data":{"namespaceWorkItemChanges":{"workItemId":"gid://gitlab/WorkItem/9002","action":"CREATED"}}}}));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| issues.read_with(cx, |v, _| v.issues_count() == 2)));

    state.update(cx, |s, cx| s.dispatch_command(ScreenCommand::OpenIssue { project_id: 10, iid: 5 }, cx));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        issues.read_with(cx, |v, _| v.selected_issue().is_some_and(|i| i.iid == 5))
            && state.read_with(cx, |s, _| s.realtime.as_ref().is_some_and(|h| {
                h.is_topic_live(&RealtimeTopic::WorkItemUpdated { work_item_id: 9001 })
            }))
    }));
    cx.update_window(window, |_, w, cx| issues.update(cx, |v, cx| v.set_fixture_comment_draft("Keep issue draft", w, cx))).unwrap();
    server.state.lock().unwrap().issues[0] = json!({"id":9001,"iid":5,"title":"Closed live issue","state":"closed","description":"updated","web_url":"https://gitlab.example.com/acme/demo/-/issues/5"});
    server.push("workItemUpdated", json!({"result":{"data":{"workItemUpdated":{"id":"gid://gitlab/WorkItem/9001"}}}}));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        issues.read_with(cx, |v, _| v.selected_issue().is_some_and(|i| i.state == "closed" && i.title == "Closed live issue"))
    }));
    assert_eq!(issues.read_with(cx, |v, cx| v.draft_text(cx)), "Keep issue draft");

    // 5. Pipeline Schedules WS (CiPipelineScheduleStatus).
    state.update(cx, |s, cx| s.set_screen(Screen::Schedules, cx));
    let sched = cx.update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_schedules_view(w, cx))).unwrap();
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        sched.read_with(cx, |v, _| v.schedules_count() == 1 && v.active_realtime_lease_count() == 1)
            && state.read_with(cx, |s, _| s.realtime.as_ref().is_some_and(|h| {
                h.is_topic_live(&RealtimeTopic::CiPipelineScheduleStatus { project_id: 10 })
            }))
    }));
    server.state.lock().unwrap().schedules.push(json!({"id":51,"description":"Hourly","ref":"main","cron":"0 * * * *","active":true}));
    server.push("ciPipelineScheduleStatusUpdated", json!({"result":{"data":{"ciPipelineScheduleStatusUpdated":{"id":"gid://gitlab/Ci::PipelineSchedule/51"}}}}));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| sched.read_with(cx, |v, _| v.schedules_count() == 2)));

    // 6. Pipeline Detail Stage WS (CiStageUpdated / CiStageStatus).
    state.update(cx, |s, cx| s.set_screen(Screen::Pipelines, cx));
    let pipes = cx.update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_pipelines_view(w, cx))).unwrap();
    assert_eq!(sched.read_with(cx, |v, _| v.active_realtime_lease_count()), 0);
    state.update(cx, |s, cx| s.dispatch_command(ScreenCommand::OpenPipeline { pipeline_id: 700 }, cx));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        pipes.read_with(cx, |v, _| v.jobs_count() == 1)
            && state.read_with(cx, |s, _| s.realtime.as_ref().is_some_and(|h| {
                h.is_topic_live(&RealtimeTopic::CiStageUpdated { stage_id: 301 })
                    && h.is_topic_live(&RealtimeTopic::CiStageStatus { stage_id: 301 })
            }))
    }));
    server.state.lock().unwrap().jobs.push(json!({"id":802,"name":"dynamic-job","stage":"test","status":"pending","web_url":"https://gitlab.example.com/acme/demo/-/jobs/802"}));
    server.push("ciStageUpdated", json!({"result":{"data":{"ciStageUpdated":{"id":"gid://gitlab/Ci::Build/802","status":"PENDING"}}}}));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| pipes.read_with(cx, |v, _| v.jobs_count() == 2)));

    // 7. Turning off offline/sign-out tears down global UserMergeRequest lease cleanly.
    state.update(cx, |s, cx| s.set_offline_mode(true, cx));
    assert!(!state.read_with(cx, |s, _| s.has_user_realtime_lease()));
}
