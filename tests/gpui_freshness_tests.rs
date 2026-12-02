use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use gpui_kit::{
    px, size, AnyWindowHandle, AppContext as _, Bounds, Entity, TestAppContext, WindowBounds,
    WindowOptions,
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
    state::{AppState, ProjectInvalidation, ScreenCommand},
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

struct MockState {
    head_sha: String,
    head_title: String,
    head_pipeline_id: u64,
    head_pipeline_status: String,
    tree_entries: Vec<Value>,
    issue_notes: Vec<Value>,
    cmd_tx: broadcast::Sender<WsPush>,
}

struct MockServer {
    addr: SocketAddr,
    state: Arc<Mutex<MockState>>,
    cmd_tx: broadcast::Sender<WsPush>,
    _task: tokio::task::JoinHandle<()>,
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self._task.abort();
    }
}

impl MockServer {
    fn start() -> Self {
        let rt = runtime_handle();
        rt.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let (cmd_tx, _) = broadcast::channel(32);
            let state = Arc::new(Mutex::new(MockState {
                head_sha: "oldsha0001".into(),
                head_title: "initial commit".into(),
                head_pipeline_id: 100,
                head_pipeline_status: "success".into(),
                tree_entries: vec![json!({
                    "id": "blob-sha-immutable", "name": "README.md", "type": "blob", "path": "README.md", "mode": "100644"
                })],
                issue_notes: vec![json!({
                    "id": 1, "body": "First issue note", "system": false,
                    "author": { "id": 7, "username": "alice", "name": "Alice" }
                })],
                cmd_tx: cmd_tx.clone(),
            }));
            let st_bg = Arc::clone(&state);
            let task = tokio::spawn(async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let st_conn = Arc::clone(&st_bg);
                    tokio::spawn(async move {
                        handle_conn(stream, st_conn).await;
                    });
                }
            });
            Self { addr, state, cmd_tx, _task: task }
        })
    }

    fn push(&self, substr: &str, payload: Value) {
        let _ = self.cmd_tx.send(WsPush { substr: substr.into(), payload });
    }
}

async fn peek_path(stream: &TcpStream) -> Option<String> {
    let mut buf = [0u8; 4096];
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let n = stream.peek(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        if let Some(pos) = buf[..n].windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..pos]);
            return head.lines().next()?.split_whitespace().nth(1).map(ToOwned::to_owned);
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
        let Ok(n) = stream.read(&mut buf[total..]).await else { break };
        if n == 0 {
            break;
        }
        total += n;
        if buf[..total].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
}

async fn handle_conn(mut stream: TcpStream, state: Arc<Mutex<MockState>>) {
    let Some(path) = peek_path(&stream).await else { return };
    if path.ends_with("/-/cable") {
        handle_ws(stream, state).await;
        return;
    }
    drain_http_head(&mut stream).await;
    let body = route_http(&path, &state);
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.shutdown().await;
}

fn route_http(path: &str, state: &Arc<Mutex<MockState>>) -> String {
    let st = state.lock().unwrap();
    if path.starts_with("/api/v4/version") {
        json!({"version": "18.6.0-ee", "revision": "rev186"}).to_string()
    } else if path.contains("/repository/commits/") {
        json!({
            "id": st.head_sha, "short_id": &st.head_sha[..7.min(st.head_sha.len())],
            "title": st.head_title, "message": st.head_title, "author_name": "Alice",
            "last_pipeline": { "id": st.head_pipeline_id, "iid": 1, "status": st.head_pipeline_status, "ref": "main", "sha": st.head_sha, "web_url": "" }
        }).to_string()
    } else if path.contains("/repository/commits") {
        json!([{
            "id": st.head_sha, "short_id": &st.head_sha[..7.min(st.head_sha.len())],
            "title": st.head_title, "message": st.head_title, "author_name": "Alice"
        }]).to_string()
    } else if path.contains("/repository/tree") {
        Value::Array(st.tree_entries.clone()).to_string()
    } else if path.contains("/repository/branches") {
        json!([{
            "name": "main", "default": true, "protected": true, "merged": false,
            "commit": { "id": st.head_sha, "short_id": "oldsha0", "title": st.head_title, "author_name": "Alice" }
        }]).to_string()
    } else if path.contains("/repository/tags") {
        "[]".into()
    } else if path.contains("/pipelines") {
        json!([{
            "id": st.head_pipeline_id, "iid": 1, "status": st.head_pipeline_status,
            "ref": "main", "sha": st.head_sha, "web_url": "https://gitlab.example.com/acme/demo/-/pipelines/100"
        }]).to_string()
    } else if path.contains("/issues/5/notes") {
        Value::Array(st.issue_notes.clone()).to_string()
    } else if path.contains("/issues") {
        json!([{
            "id": 9001, "iid": 5, "title": "Realtime issue", "state": "opened",
            "description": "desc", "web_url": "https://gitlab.example.com/acme/demo/-/issues/5"
        }]).to_string()
    } else if path.contains("/merge_requests") {
        "[]".into()
    } else if path.contains("/languages") {
        "{}".into()
    } else if path.contains("/projects/10") {
        json!({
            "id": 10, "name": "demo", "path_with_namespace": "acme/demo",
            "default_branch": "main", "web_url": "https://gitlab.example.com/acme/demo",
            "star_count": 1, "forks_count": 0, "open_issues_count": 1
        }).to_string()
    } else {
        "[]".into()
    }
}

async fn handle_ws(stream: TcpStream, state: Arc<Mutex<MockState>>) {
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
            _ = ping.tick() => {
                if ws.send(TungMsg::Text(r#"{"type":"ping","message":1}"#.into())).await.is_err() {
                    break;
                }
            }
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

fn mount_shell(
    server: &MockServer,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<AppShell>, Entity<AppState>) {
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
        id: 10,
        name: "demo".into(),
        path_with_namespace: "acme/demo".into(),
        default_branch: Some("main".into()),
        web_url: "https://gitlab.example.com/acme/demo".into(),
        last_activity_at: None,
        star_count: 1,
        avatar_url: None,
    };
    let (window, shell) = cx.update(|cx| {
        let state = cx.new(|_| {
            let mut s = AppState::from_parts(
                vec![host.clone()],
                Some(host),
                vec![project.clone()],
                Prefs::default(),
                "Ready",
            );
            s.current_user = Some(User {
                id: 7,
                username: "alice".into(),
                name: "Alice".into(),
                avatar_url: None,
            });
            s
        });
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1400.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open headless shell")
    });
    let state = cx
        .update_window(window, |_, _, cx| {
            let state = shell.read(cx).state().clone();
            state.update(cx, |s, cx| {
                s.set_offline_mode(false, cx);
                s.attach_realtime_hub_with_config(fast_rt_config(), cx);
                s.select_project_on_screen(project, Screen::ProjectOverview, cx);
                let tid = s.active_tab_id;
                s.set_project_permissions_for_tab(
                    tid,
                    ProjectPermissions::with_level(ACCESS_MAINTAINER, false),
                    cx,
                );
            });
            state
        })
        .unwrap();
    (window, shell, state)
}

fn spin_until(
    cx: &mut TestAppContext,
    timeout: Duration,
    mut pred: impl FnMut(&mut TestAppContext) -> bool,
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

#[gpui_kit::test]
fn merge_mr_invalidates_overview_keeps_immutable_blobs_and_streams_live_ci(cx: &mut TestAppContext) {
    let server = MockServer::start();
    let (window, shell, state) = mount_shell(&server, cx);

    let ov = cx
        .update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_overview_view(w, cx)))
        .unwrap();
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        ov.read_with(cx, |v, _| v.latest_commit().is_some_and(|c| c.id == "oldsha0001"))
    }));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        state.read_with(cx, |s, _| {
            s.realtime
                .as_ref()
                .is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiPipelineStatuses { project_id: 10 }))
        })
    }));

    // Insert an immutable Git blob into RepoCache and confirm it survives MR merge invalidation.
    let origin = state.read_with(cx, |s, _| s.gitlab.as_ref().unwrap().origin().ascii_serialization());
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        cx.update(|cx| cx.global::<RepoCache>().get_tree(&origin, 10, "main", "").is_some())
    }));
    cx.update(|cx| {
        let cache = cx.global::<RepoCache>().clone();
        cache.insert_blob(
            cache.generation(),
            &origin,
            10,
            "blob-sha-immutable",
            RepoBlob {
                sha: Some("blob-sha-immutable".into()),
                size_bytes: 5,
                kind: RepoBlobKind::Text("hello".into()),
            },
        );
    });

    // Switch away to MergeRequests: Overview must drop its WS lease.
    state.update(cx, |s, cx| s.set_screen(Screen::MergeRequests, cx));
    cx.run_until_parked();
    assert_eq!(ov.read_with(cx, |v, _| v.active_realtime_lease_count()), 0);

    // Simulate MR Merge mutation on server + app invalidation bus.
    {
        let mut st = server.state.lock().unwrap();
        st.head_sha = "mergesha02".into();
        st.head_title = "Merge branch 'feat' into 'main'".into();
        st.head_pipeline_id = 200;
        st.head_pipeline_status = "running".into();
        st.tree_entries.push(json!({
            "id": "blob-new", "name": "new.rs", "type": "blob", "path": "new.rs", "mode": "100644"
        }));
    }
    state.update(cx, |s, cx| s.notify_project_changed(10, ProjectInvalidation::AFTER_MR_MERGE, cx));
    cx.update(|cx| {
        let cache = cx.global::<RepoCache>();
        assert!(cache.get_tree(&origin, 10, "main", "").is_none(), "mutable tree must be evicted on merge");
        assert!(cache.get_blob(&origin, 10, "blob-sha-immutable").is_some(), "immutable blob SHA must stay cached");
    });

    // Return to ProjectOverview without manual Refresh: must immediately load merge commit + running CI.
    state.update(cx, |s, cx| s.set_screen(Screen::ProjectOverview, cx));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        ov.read_with(cx, |v, _| {
            v.latest_commit().is_some_and(|c| {
                c.id == "mergesha02"
                    && c.last_pipeline.as_ref().is_some_and(|p| p.id == 200 && p.status == "running")
            })
        })
    }));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        state.read_with(cx, |s, _| {
            s.realtime
                .as_ref()
                .is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiPipelineStatuses { project_id: 10 }))
        })
    }));

    // Live WS update flips the running CI status to success in-place with zero manual refresh.
    server.push("ciPipelineStatusesUpdated", json!({
        "result": { "data": { "ciPipelineStatusesUpdated": { "id": "gid://gitlab/Ci::Pipeline/200", "status": "SUCCESS" } } }
    }));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        ov.read_with(cx, |v, _| {
            v.latest_commit().is_some_and(|c| c.last_pipeline.as_ref().is_some_and(|p| p.status == "success"))
        })
    }));

    // Teammate pushes a brand-new commit/pipeline while user sits on Overview -> live commit banner refresh.
    {
        let mut st = server.state.lock().unwrap();
        st.head_sha = "pushsha003".into();
        st.head_title = "feat: teammate push".into();
        st.head_pipeline_id = 201;
        st.head_pipeline_status = "running".into();
    }
    server.push("ciPipelineStatusesUpdated", json!({
        "result": { "data": { "ciPipelineStatusesUpdated": { "id": "gid://gitlab/Ci::Pipeline/201", "status": "RUNNING" } } }
    }));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        ov.read_with(cx, |v, _| {
            v.latest_commit().is_some_and(|c| {
                c.id == "pushsha003"
                    && c.last_pipeline.as_ref().is_some_and(|p| p.id == 201 && p.status == "running")
            })
        })
    }));
}

#[gpui_kit::test]
fn commits_branches_repository_and_issues_stay_fresh_and_realtime(cx: &mut TestAppContext) {
    let server = MockServer::start();
    {
        let mut st = server.state.lock().unwrap();
        st.head_pipeline_status = "running".into();
    }
    let (window, shell, state) = mount_shell(&server, cx);

    // 1. Commits receives live WS pipeline update.
    state.update(cx, |s, cx| s.set_screen(Screen::Commits, cx));
    let commits = cx
        .update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_commits_view(w, cx)))
        .unwrap();
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        commits.read_with(cx, |v, _| v.pipeline_status_for_sha("oldsha0001") == Some("running"))
    }));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        state.read_with(cx, |s, _| {
            s.realtime
                .as_ref()
                .is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiPipelineStatuses { project_id: 10 }))
        })
    }));
    server.push("ciPipelineStatusesUpdated", json!({
        "result": { "data": { "ciPipelineStatusesUpdated": { "id": "gid://gitlab/Ci::Pipeline/100", "status": "SUCCESS" } } }
    }));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        commits.read_with(cx, |v, _| v.pipeline_status_for_sha("oldsha0001") == Some("success"))
    }));

    // 2. Branches receives live WS pipeline update, and Commits releases its WS lease.
    state.update(cx, |s, cx| s.set_screen(Screen::Branches, cx));
    let branches = cx
        .update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_branches_view(w, cx)))
        .unwrap();
    assert_eq!(commits.read_with(cx, |v, _| v.active_realtime_lease_count()), 0);
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        branches.read_with(cx, |v, _| v.pipeline_status(100) == Some("running") && v.active_realtime_lease_count() >= 1)
    }));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        state.read_with(cx, |s, _| {
            s.realtime
                .as_ref()
                .is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiPipelineStatuses { project_id: 10 }))
        })
    }));
    server.push("ciPipelineStatusesUpdated", json!({
        "result": { "data": { "ciPipelineStatusesUpdated": { "id": "gid://gitlab/Ci::Pipeline/100", "status": "FAILED" } } }
    }));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        branches.read_with(cx, |v, _| v.pipeline_status(100) == Some("failed"))
    }));

    // 3. Repository revalidates root tree after MR merge invalidation.
    state.update(cx, |s, cx| s.set_screen(Screen::Repository, cx));
    let repo = cx
        .update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_repo_view(w, cx)))
        .unwrap();
    assert_eq!(branches.read_with(cx, |v, _| v.active_realtime_lease_count()), 0);
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        repo.read_with(cx, |v, _| v.root_entry_names() == vec!["README.md".to_string()])
    }));
    server.state.lock().unwrap().tree_entries.push(json!({
        "id": "blob-2", "name": "lib.rs", "type": "blob", "path": "lib.rs", "mode": "100644"
    }));
    state.update(cx, |s, cx| s.notify_project_changed(10, ProjectInvalidation::AFTER_MR_MERGE, cx));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        repo.read_with(cx, |v, _| v.root_entry_names().contains(&"lib.rs".to_string()))
    }));

    // 4. Issue Detail streams live notes via NoteableNotes while preserving unsent draft text.
    state.update(cx, |s, cx| s.set_screen(Screen::Issues, cx));
    let issues = cx
        .update_window(window, |_, w, cx| shell.update(cx, |s, cx| s.ensure_issues_view(w, cx)))
        .unwrap();
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        issues.read_with(cx, |v, _| v.notes_count() == 0 && v.active_realtime_lease_count() == 0)
    }));
    state.update(cx, |s, cx| s.dispatch_command(ScreenCommand::OpenIssue { project_id: 10, iid: 5 }, cx));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        issues.read_with(cx, |v, _| v.notes_count() == 1)
    }));
    cx.update_window(window, |_, w, cx| {
        issues.update(cx, |v, cx| v.set_fixture_comment_draft("WIP issue draft", w, cx));
    })
    .unwrap();
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        state.read_with(cx, |s, _| {
            s.realtime.as_ref().is_some_and(|h| {
                h.is_topic_live(&RealtimeTopic::NoteableNotes {
                    project_id: 10,
                    noteable_type: "issue",
                    noteable_id: 9001,
                })
            })
        })
    }));
    server.state.lock().unwrap().issue_notes.push(json!({
        "id": 2, "body": "Live teammate note", "system": false,
        "author": { "id": 8, "username": "bob", "name": "Bob" }
    }));
    server.push("Noteable::NotesChannel", json!({"event": "updated"}));
    assert!(spin_until(cx, Duration::from_secs(4), |cx| {
        issues.read_with(cx, |v, _| v.notes_count() == 2)
    }));
    assert_eq!(issues.read_with(cx, |v, cx| v.draft_text(cx)), "WIP issue draft");
}
