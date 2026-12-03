use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::{
    component::WindowExt as _,
    px, size,
    test::TestWindowExt as _,
    AppContext as _, Bounds, TestAppContext, WindowBounds, WindowOptions,
};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use gitlab_for_mac::config::HostAuth;
use gitlab_for_mac::gitlab::{
    Branch, BranchCommit, BranchScope, MergeRequest, Pipeline, Project, ProjectPermissions,
    RepoCommit, RepoTag, RepoTagCommit, RepoTagRelease, SortDir, ACCESS_DEVELOPER,
    ACCESS_MAINTAINER, ACCESS_REPORTER,
};
use gitlab_for_mac::gpui_app::{init_app, shell::AppShell, state::AppState};
use gitlab_for_mac::nav::Screen;
use gitlab_for_mac::prefs::Prefs;
use gitlab_for_mac::runtime::runtime_handle;

fn sample_project() -> Project {
    Project {
        id: 404,
        name: "demo-api".into(),
        path_with_namespace: "acme/backend/demo-api".into(),
        default_branch: Some("main".into()),
        web_url: "https://gitlab.example.com/acme/backend/demo-api".into(),
        last_activity_at: Some("2026-11-28T00:00:00Z".into()),
        star_count: 5,
        avatar_url: None,
    }
}

fn mount_shell(cx: &mut TestAppContext) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<AppShell>) {
    cx.update(init_app);
    cx.update(|cx| {
        let host = HostAuth {
            hostname: "gitlab.example.com".into(),
            api_host: "gitlab.example.com".into(),
            api_protocol: "https".into(),
            token: "glpat-fixture".into(),
            user: Some("alice".into()),
        };
        let state = cx.new(|_| {
            AppState::from_parts(vec![host.clone()], Some(host), vec![sample_project()], Prefs::default(), "Ready")
        });
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1440.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open headless shell")
    })
}

fn sample_pipeline(id: u64, git_ref: &str, sha: &str, status: &str) -> Pipeline {
    Pipeline {
        id,
        iid: Some(id),
        status: status.into(),
        git_ref: git_ref.into(),
        sha: sha.into(),
        web_url: format!("https://gitlab.example.com/acme/backend/demo-api/-/pipelines/{id}"),
        created_at: Some("2026-11-26T10:00:00Z".into()),
        updated_at: Some("2026-11-26T10:05:00Z".into()),
        source: Some("push".into()),
    }
}

fn sample_mr(iid: u64, branch: &str, state: &str) -> MergeRequest {
    serde_json::from_value(serde_json::json!({
        "id": 9000 + iid,
        "iid": iid,
        "title": format!("MR for {branch}"),
        "state": state,
        "source_branch": branch,
        "target_branch": "main",
        "web_url": format!("https://gitlab.example.com/acme/backend/demo-api/-/merge_requests/{iid}")
    }))
    .expect("deserialize fixture MR")
}

#[gpui_kit::test]
fn commits_timeline_groups_by_date_and_toggles_split_diff(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project_on_screen(proj, Screen::Commits, cx));
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let commits = vec![
            RepoCommit {
                id: "1111aaaa2222bbbb".into(), short_id: "1111aaaa".into(),
                title: "Merge branch 'feat/timeline' into 'main'".into(),
                message: "Merge branch 'feat/timeline' into 'main'".into(),
                author_name: "alice".into(), author_email: None,
                authored_date: Some("2026-11-26T10:00:00Z".into()), committed_date: None, created_at: None,
                web_url: None, last_pipeline: None,
            },
            RepoCommit {
                id: "2222bbbb3333cccc".into(), short_id: "2222bbbb".into(),
                title: "feat: group commits by day".into(), message: "feat: group commits by day".into(),
                author_name: "bob".into(), author_email: None,
                authored_date: Some("2026-11-26T08:00:00Z".into()), committed_date: None, created_at: None,
                web_url: None, last_pipeline: None,
            },
            RepoCommit {
                id: "3333cccc4444dddd".into(), short_id: "3333cccc".into(),
                title: "chore: init repo".into(), message: "chore: init repo".into(),
                author_name: "carol".into(), author_email: None,
                authored_date: Some("2026-11-25T15:00:00Z".into()), committed_date: None, created_at: None,
                web_url: None, last_pipeline: None,
            },
        ];
        let tags = vec![RepoTag {
            name: "v1.1.0".into(),
            commit: Some(RepoTagCommit { id: "1111aaaa2222bbbb".into(), short_id: "1111aaaa".into(), ..Default::default() }),
            ..Default::default()
        }];
        let pipes = vec![sample_pipeline(701, "main", "1111aaaa2222bbbb", "success")];

        let view = shell.update(cx, |s, cx| s.ensure_commits_view(win, cx));
        view.update(cx, |v, cx| {
            v.set_fixture_data(commits, None, vec![], None, cx);
            v.set_fixture_enrichments(vec![], tags, pipes, cx);
        });
        win.render_frame(cx);

        assert!(!view.read(cx).is_split_mode());
        assert!(win.find("commits-timeline-view").visible());
        assert!(win.find("commit-date-group-0").visible());
        assert!(win.find("commit-date-group-1").visible());
        assert!(win.find("commit-pipe-0").visible());

        // Clicking a commit card opens the split diff view cleanly.
        win.click("commit-row-0", cx);
        win.render_frame(cx);
        assert!(view.read(cx).is_split_mode());

        // Clicking Timeline collapses back to the full-width timeline.
        win.click("commits-back-timeline", cx);
        win.render_frame(cx);
        assert!(!view.read(cx).is_split_mode());
        assert!(win.find("commits-timeline-view").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn branches_screen_splits_active_and_stale_and_navigates_to_mr(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project_on_screen(proj, Screen::Branches, cx));
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let mk = |name: &str, default: bool, protected: bool, merged: bool, sha: &str, date: &str| Branch {
            name: name.into(), default, protected, merged,
            web_url: Some(format!("https://gitlab.example.com/acme/backend/demo-api/-/tree/{name}")),
            commit: Some(BranchCommit {
                id: sha.into(), short_id: sha[..8].into(), title: format!("commit on {name}"),
                committed_date: Some(date.into()), ..Default::default()
            }),
            ..Default::default()
        };
        let branches = vec![
            mk("main", true, true, false, "aaaa111100000000", "2026-11-27T10:00:00Z"),
            mk("feat/one", false, false, false, "bbbb222200000000", "2026-11-26T10:00:00Z"),
            mk("feat/two", false, false, true, "cccc333300000000", "2026-11-25T10:00:00Z"),
            mk("feat/three", false, false, false, "dddd444400000000", "2026-11-24T10:00:00Z"),
            mk("feat/four", false, false, false, "eeee555500000000", "2026-11-23T10:00:00Z"),
            mk("feat/five", false, false, false, "ffff666600000000", "2026-11-22T10:00:00Z"),
            mk("legacy/old-work", false, false, true, "9999000011112222", "2025-01-10T10:00:00Z"),
        ];
        let pipes = vec![sample_pipeline(801, "main", "aaaa111100000000", "success")];
        let mrs = vec![sample_mr(42, "feat/one", "opened"), sample_mr(41, "feat/two", "merged")];

        let view = shell.update(cx, |s, cx| s.ensure_branches_view(win, cx));
        view.update(cx, |v, cx| v.set_fixture_data(branches, pipes, mrs, cx));
        win.render_frame(cx);

        assert_eq!(view.read(cx).scope(), BranchScope::Overview);
        assert!(win.find("branch-section-active").visible());
        assert!(win.find("branch-section-stale").visible());
        assert!(win.find("branch-more-active").visible());
        assert!(win.find("br-pipe-active-0").visible());
        assert!(win.find("br-mr-active-1").visible());

        // "Show more active branches" switches to the Active tab with all 6 active rows.
        win.click("branch-more-active", cx);
        win.render_frame(cx);
        assert_eq!(view.read(cx).scope(), BranchScope::Active);
        assert!(win.find("branch-row-active-5").visible());

        // Switching to Stale and All tabs works cleanly.
        win.click("branch-tab-Stale", cx);
        win.render_frame(cx);
        assert_eq!(view.read(cx).scope(), BranchScope::Stale);
        assert!(win.find("branch-row-stale-0").visible());

        win.click("branch-tab-All", cx);
        win.render_frame(cx);
        assert_eq!(view.read(cx).scope(), BranchScope::All);
        assert!(win.find("branch-section-all").visible());

        // Clicking a linked MR pill jumps to MergeRequests screen.
        win.click("br-mr-all-1", cx);
        win.render_frame(cx);
        assert_eq!(shell.read(cx).state().read(cx).active_tab().screen, Screen::MergeRequests);
    })
    .unwrap();
}

#[gpui_kit::test]
fn tags_screen_renders_release_link_annotation_and_sorts(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project_on_screen(proj, Screen::Tags, cx));
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let tags = vec![
            RepoTag {
                name: "v1.0.0".into(),
                commit: Some(RepoTagCommit {
                    id: "11110000aaaa".into(), short_id: "11110000".into(),
                    title: "Initial release".into(), committed_date: Some("2026-11-01T10:00:00Z".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            RepoTag {
                name: "v1.1.0".into(),
                message: Some("Line 1: summary\nLine 2: details\nLine 3: fixes\nLine 4: breaking\nLine 5: footer".into()),
                protected: true,
                commit: Some(RepoTagCommit {
                    id: "22220000bbbb".into(), short_id: "22220000".into(),
                    title: "Merge release branch".into(), committed_date: Some("2026-11-26T10:00:00Z".into()),
                    ..Default::default()
                }),
                release: Some(RepoTagRelease {
                    tag_name: "v1.1.0".into(),
                    description: Some("### Highlights\n- Item 1\n- Item 2\n- Item 3\n- Item 4".into()),
                }),
                ..Default::default()
            },
        ];
        let pipes = vec![sample_pipeline(901, "v1.1.0", "22220000bbbb", "success")];
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        view.update(cx, |v, cx| v.set_fixture_data(tags, pipes, cx));
        win.render_frame(cx);

        assert!(win.find("tags-screen").visible());
        assert!(win.find("tag-row-0").visible());
        assert!(win.find("tag-release-0").visible());
        assert!(win.find("tag-msg-0").visible());
        assert!(win.find("tag-msg-copy-0").visible());
        assert!(win.find("tag-release-notes-0").visible());
        assert!(win.find("tag-release-notes-copy-0").visible());
        assert!(win.find("tag-pipe-0").visible());
        assert_eq!(view.read(cx).sort_dir(), SortDir::Desc);

        win.click("tag-msg-copy-0", cx);
        win.render_frame(cx);
        assert_eq!(
            cx.read_from_clipboard().and_then(|c| c.text()),
            Some("Line 1: summary\nLine 2: details\nLine 3: fixes\nLine 4: breaking\nLine 5: footer".into())
        );

        win.click("tag-release-notes-copy-0", cx);
        win.render_frame(cx);
        assert_eq!(
            cx.read_from_clipboard().and_then(|c| c.text()),
            Some("### Highlights\n- Item 1\n- Item 2\n- Item 3\n- Item 4".into())
        );

        win.click("tags-sort-dir", cx);
        win.render_frame(cx);
        assert_eq!(view.read(cx).sort_dir(), SortDir::Asc);

        win.click("tags-sort-dir", cx);
        win.render_frame(cx);
        win.click("tag-release-0", cx);
        win.render_frame(cx);
        assert_eq!(shell.read(cx).state().read(cx).active_tab().screen, Screen::Releases);
    })
    .unwrap();
}

#[gpui_kit::test]
fn new_tag_form_validates_updates_breadcrumb_and_respects_from_ref(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| {
            s.select_project_on_screen(proj, Screen::Tags, cx);
            let tid = s.active_tab_id;
            s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_DEVELOPER, false), cx);
        });
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        view.update(cx, |v, cx| {
            v.set_fixture_branches(
                vec![
                    Branch { name: "main".into(), default: true, protected: true, ..Default::default() },
                    Branch { name: "release/1.2".into(), ..Default::default() },
                ],
                cx,
            );
        });
        win.render_frame(cx);

        assert!(win.find("tags-empty-state").visible());
        assert!(win.find("tags-empty-new").visible());
        assert!(win.find("tags-new").visible());

        // Clicking "New tag" opens the 1:1 New tag sub-view and updates panel breadcrumb.
        win.click("tags-empty-new", cx);
        win.render_frame(cx);
        assert!(view.read(cx).is_creating_tag());
        assert_eq!(view.read(cx).selected_create_from(), Some("main"));
        assert!(win.find("tags-new-screen").visible());
        assert!(win.find("new-tag-form").visible());
        assert!(win.find("tag-name-field").visible());
        assert!(win.find("tag-new-ref-select").visible());
        assert!(win.find("tag-message-field").visible());
        assert!(win.find("tag-new-release-link").visible());
        assert!(win.find("tag-new-lightweight-link").visible());
        assert!(win.find("bc-tags-list").visible());
        assert!(win.find("bc-tags-new").visible());

        // Client-side validation blocks empty and invalid tag names with inline alert.
        win.click("tag-new-submit", cx);
        win.render_frame(cx);
        assert_eq!(view.read(cx).new_tag_error(), Some("Tag name is required."));
        assert!(win.find("tag-new-error").visible());

        view.update(cx, |v, cx| v.set_fixture_new_tag_inputs("v1.0 0", "Draft notes", win, cx));
        assert!(view.read(cx).has_unsent_draft(cx));
        win.click("tag-new-submit", cx);
        win.render_frame(cx);
        assert_eq!(
            view.read(cx).new_tag_error(),
            Some("Tag name invalid. Tag names cannot have spaces in them.")
        );

        win.click("tag-new-error-dismiss", cx);
        win.render_frame(cx);
        assert_eq!(view.read(cx).new_tag_error(), None);
        assert!(view.read(cx).has_unsent_draft(cx));

        // Clicking "Tags" in breadcrumb returns cleanly to the list.
        win.click("bc-tags-list", cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        win.render_frame(cx);
        assert!(!view.read(cx).is_creating_tag());
        assert!(win.find("tags-screen").visible());

        // Opening New tag from Project Overview pre-fills Create from with that ref.
        let state = shell.read(cx).state().clone();
        state.update(cx, |s, cx| s.open_new_tag(Some("release/1.2".into()), cx));
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        win.render_frame(cx);
        assert!(view.read(cx).is_creating_tag());
        assert_eq!(view.read(cx).selected_create_from(), Some("release/1.2"));

        win.click("tag-new-cancel", cx);
        win.render_frame(cx);
        assert!(!view.read(cx).is_creating_tag());
    })
    .unwrap();
}

#[derive(Default)]
struct TagApiMockState {
    fail_next_with_400: bool,
    created_payloads: Vec<Value>,
    tags: Vec<Value>,
}

fn start_tag_mock_server(state: Arc<Mutex<TagApiMockState>>) -> (std::net::SocketAddr, tokio::task::JoinHandle<()>) {
    runtime_handle().block_on(async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let st = Arc::clone(&state);
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 4096];
                    let mut header_end = None;
                    let mut content_len = 0usize;
                    while let Ok(n) = stream.read(&mut tmp).await {
                        if n == 0 { break; }
                        buf.extend_from_slice(&tmp[..n]);
                        if header_end.is_none()
                            && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                        {
                            let head = String::from_utf8_lossy(&buf[..pos]);
                            for line in head.lines() {
                                if let Some((k, v)) = line.split_once(':')
                                    && k.eq_ignore_ascii_case("content-length")
                                {
                                    content_len = v.trim().parse().unwrap_or(0);
                                }
                            }
                            header_end = Some(pos + 4);
                        }
                        if let Some(end) = header_end && buf.len() >= end + content_len { break; }
                    }
                    let Some(end) = header_end else { return; };
                    let head = String::from_utf8_lossy(&buf[..end]);
                    let first = head.lines().next().unwrap_or("");
                    let mut parts = first.split_whitespace();
                    let method = parts.next().unwrap_or("");
                    let path = parts.next().unwrap_or("");
                    let body_bytes = &buf[end..(end + content_len).min(buf.len())];

                    let (status, json_body) = if method == "POST" && path == "/api/v4/projects/404/repository/tags" {
                        let req: Value = serde_json::from_slice(body_bytes).unwrap_or_default();
                        let mut guard = st.lock().unwrap();
                        if guard.fail_next_with_400 {
                            guard.fail_next_with_400 = false;
                            ("400 Bad Request", json!({"message": "Tag v1.2.0 already exists"}).to_string())
                        } else {
                            let name = req["tag_name"].as_str().unwrap_or("").to_string();
                            let msg = req.get("message").and_then(Value::as_str).map(ToOwned::to_owned);
                            guard.created_payloads.push(req);
                            let tag_json = json!({
                                "name": name,
                                "message": msg,
                                "target": "8be0fca100000000000000000000000000000000",
                                "protected": false,
                                "commit": {
                                    "id": "8be0fca100000000000000000000000000000000",
                                    "short_id": "8be0fca1",
                                    "title": "Release prep",
                                    "committed_date": "2026-12-01T10:00:00Z"
                                },
                                "release": null
                            });
                            guard.tags.insert(0, tag_json.clone());
                            ("201 Created", tag_json.to_string())
                        }
                    } else if method == "GET" && path.starts_with("/api/v4/projects/404/repository/tags") {
                        let guard = st.lock().unwrap();
                        ("200 OK", Value::Array(guard.tags.clone()).to_string())
                    } else if method == "GET" && path.starts_with("/api/v4/projects/404/repository/branches") {
                        ("200 OK", json!([{"name":"main","default":true,"protected":true,"merged":false}]).to_string())
                    } else if method == "GET" && path == "/api/v4/projects/404/repository/commits/8be0fca1" {
                        ("200 OK", json!({
                            "id": "8be0fca100000000000000000000000000000000",
                            "short_id": "8be0fca1",
                            "title": "Release prep",
                            "message": "Release prep",
                            "author_name": "alice"
                        }).to_string())
                    } else if method == "GET" && path.starts_with("/api/v4/projects/404/pipelines") {
                        ("200 OK", "[]".to_string())
                    } else {
                        ("404 Not Found", json!({"message": "404 Not Found"}).to_string())
                    };

                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json_body}",
                        json_body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                });
            }
        });
        (addr, task)
    })
}

#[gpui_kit::test]
fn create_tag_submits_preserves_draft_on_error_and_creates_annotated_and_lightweight_tags(
    cx: &mut TestAppContext,
) {
    cx.background_executor.allow_parking();
    let mock_state = Arc::new(Mutex::new(TagApiMockState {
        fail_next_with_400: true,
        created_payloads: Vec::new(),
        tags: Vec::new(),
    }));
    let (addr, server_task) = start_tag_mock_server(Arc::clone(&mock_state));

    cx.update(init_app);
    let (window, shell) = cx.update(|cx| {
        let host = HostAuth {
            hostname: "gitlab.example.com".into(),
            api_host: format!("127.0.0.1:{}", addr.port()),
            api_protocol: "http".into(),
            token: "glpat-fixture".into(),
            user: Some("alice".into()),
        };
        let state = cx.new(|_| {
            let mut s = AppState::from_parts(
                vec![host.clone()],
                Some(host),
                vec![sample_project()],
                Prefs::default(),
                "Ready",
            );
            s.offline_mode = false;
            s
        });
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1440.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open headless shell")
    });

    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| {
            s.select_project_on_screen(proj, Screen::Tags, cx);
            let tid = s.active_tab_id;
            s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_DEVELOPER, false), cx);
        });
    })
    .unwrap();
    cx.run_until_parked();

    // 1. Open New tag, type annotated tag, hit 400 error -> inline alert shown & draft preserved.
    cx.update_window(window, |_, win, cx| {
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        win.render_frame(cx);
        win.click("tags-new", cx);
        win.render_frame(cx);
        view.update(cx, |v, cx| {
            v.set_fixture_new_tag_inputs("v1.2.0", "Release v1.2.0 notes", win, cx);
            v.set_fixture_ref_search("8be0fca1", win, cx);
        });
        win.click("tag-new-submit", cx);
    })
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let has_err = cx
            .update_window(window, |_, win, cx| {
                let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
                view.read(cx).new_tag_error() == Some("Tag v1.2.0 already exists")
                    && view.read(cx).commit_match_shas() == vec!["8be0fca100000000000000000000000000000000"]
            })
            .unwrap();
        if has_err { break; }
        assert!(Instant::now() < deadline, "timed out waiting for inline 400 tag error");
        std::thread::sleep(Duration::from_millis(15));
    }

    // 2. Retry same preserved draft -> succeeds with 201 Created, closes form, shows new tag.
    cx.update_window(window, |_, win, cx| {
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        assert!(view.read(cx).is_creating_tag());
        assert!(view.read(cx).has_unsent_draft(cx));
        win.render_frame(cx);
        assert!(win.find("tag-new-error").visible());
        win.click("tag-new-submit", cx);
    })
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let done = cx
            .update_window(window, |_, win, cx| {
                let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
                !view.read(cx).is_creating_tag() && view.read(cx).tags_count() == 1
            })
            .unwrap();
        if done { break; }
        assert!(Instant::now() < deadline, "timed out waiting for annotated tag creation");
        std::thread::sleep(Duration::from_millis(15));
    }

    // 3. Create lightweight tag (empty message) -> payload must omit `message`.
    cx.update_window(window, |_, win, cx| {
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        win.render_frame(cx);
        assert!(win.find("tag-row-0").visible());
        win.click("tags-new", cx);
        win.render_frame(cx);
        view.update(cx, |v, cx| v.set_fixture_new_tag_inputs("v1.2.1", "   ", win, cx));
        win.click("tag-new-submit", cx);
    })
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let count = mock_state.lock().unwrap().created_payloads.len();
        if count == 2 { break; }
        assert!(Instant::now() < deadline, "timed out waiting for lightweight tag creation");
        std::thread::sleep(Duration::from_millis(15));
    }

    let payloads = mock_state.lock().unwrap().created_payloads.clone();
    assert_eq!(payloads[0], json!({
        "tag_name": "v1.2.0",
        "ref": "main",
        "message": "Release v1.2.0 notes"
    }));
    assert_eq!(payloads[1], json!({
        "tag_name": "v1.2.1",
        "ref": "main"
    }));
    assert!(payloads[1].get("message").is_none(), "lightweight tag must omit message field");

    server_task.abort();
}

#[gpui_kit::test]
fn create_tag_paginates_branches_and_searches_remote_branches_for_main(cx: &mut TestAppContext) {
    cx.background_executor.allow_parking();
    let (addr, server_task) = runtime_handle().block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else { break; };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]);
                    let path = head.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("");
                    let (extra_hdr, body) = if path.starts_with("/api/v4/projects/404/repository/branches?search=release-main") {
                        ("", json!([{"name":"release-main","default":false,"protected":true,"merged":false}]).to_string())
                    } else if path.starts_with("/api/v4/projects/404/repository/branches") && path.contains("page=2") {
                        ("", json!([
                            {"name":"main","default":false,"protected":true,"merged":false},
                            {"name":"develop","default":true,"protected":true,"merged":false}
                        ]).to_string())
                    } else if path.starts_with("/api/v4/projects/404/repository/branches") {
                        ("X-Next-Page: 2\r\n", json!([
                            {"name":"chore/a","default":false,"protected":false,"merged":false},
                            {"name":"feat/b","default":false,"protected":false,"merged":false}
                        ]).to_string())
                    } else {
                        ("", "[]".to_string())
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n{extra_hdr}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                });
            }
        });
        (addr, task)
    });

    cx.update(init_app);
    let (window, shell) = cx.update(|cx| {
        let host = HostAuth {
            hostname: "gitlab.example.com".into(),
            api_host: format!("127.0.0.1:{}", addr.port()),
            api_protocol: "http".into(),
            token: "glpat-fixture".into(),
            user: Some("alice".into()),
        };
        let mut proj = sample_project();
        proj.default_branch = Some("develop".into());
        let state = cx.new(|_| {
            let mut s = AppState::from_parts(vec![host.clone()], Some(host), vec![proj], Prefs::default(), "Ready");
            s.offline_mode = false;
            s
        });
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1440.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open headless shell")
    });

    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| {
            s.select_project_on_screen(proj, Screen::Tags, cx);
            let tid = s.active_tab_id;
            s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_DEVELOPER, false), cx);
        });
    })
    .unwrap();

    // 1. Multi-page branches load fetches Page 2 (`main` + `develop`) and puts default first.
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let loaded = cx
            .update_window(window, |_, win, cx| {
                let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
                let names = view.read(cx).branch_names();
                names.len() == 4 && names[0] == "develop" && names.contains(&"main".to_string())
            })
            .unwrap();
        if loaded { break; }
        assert!(Instant::now() < deadline, "timed out waiting for paginated branches including main");
        std::thread::sleep(Duration::from_millis(15));
    }

    // 2. Open New tag, open Create from popover, and search remote-only branch `release-main`.
    cx.update_window(window, |_, win, cx| {
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        win.render_frame(cx);
        win.click("tags-new", cx);
        win.render_frame(cx);
        assert_eq!(view.read(cx).selected_create_from(), Some("develop"));
        win.click("tag-new-ref-select", cx);
        win.render_frame(cx);
        // `main` from page 2 is immediately selectable in Branches (index 2 after chore/a, feat/b).
        assert!(win.find("tag-new-ref-branch-2").visible());
        view.update(cx, |v, cx| v.set_fixture_ref_search("release-main", win, cx));
    })
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let found = cx
            .update_window(window, |_, win, cx| {
                let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
                view.read(cx).remote_branch_match_names() == vec!["release-main"]
            })
            .unwrap();
        if found { break; }
        assert!(Instant::now() < deadline, "timed out waiting for server-side branch search");
        std::thread::sleep(Duration::from_millis(15));
    }

    cx.update_window(window, |_, win, cx| {
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        win.render_frame(cx);
        win.click("tag-new-ref-branch-0", cx);
        win.render_frame(cx);
        assert_eq!(view.read(cx).selected_create_from(), Some("release-main"));
    })
    .unwrap();

    server_task.abort();
}

#[gpui_kit::test]
fn tags_delete_respects_permissions_and_protected_tag_confirmation(cx: &mut TestAppContext) {
    cx.background_executor.allow_parking();
    let deleted_paths: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let remaining_tags: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![
        json!({
            "name": "release/v2.0.0",
            "protected": true,
            "commit": { "id": "aaaa2222bbbb", "short_id": "aaaa2222", "title": "v2", "committed_date": "2026-11-28T10:00:00Z" }
        }),
        json!({
            "name": "v1.0.0",
            "protected": false,
            "commit": { "id": "1111aaaa2222", "short_id": "1111aaaa", "title": "v1", "committed_date": "2026-11-01T10:00:00Z" }
        }),
    ]));

    let (del_srv, tags_srv) = (Arc::clone(&deleted_paths), Arc::clone(&remaining_tags));
    let (addr, server_task) = runtime_handle().block_on(async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else { break; };
                let (del_c, tags_c) = (Arc::clone(&del_srv), Arc::clone(&tags_srv));
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]);
                    let mut parts = head.lines().next().unwrap_or("").split_whitespace();
                    let method = parts.next().unwrap_or("");
                    let path = parts.next().unwrap_or("");
                    let (status, body) = if method == "DELETE"
                        && let Some(enc) = path.strip_prefix("/api/v4/projects/404/repository/tags/")
                    {
                        del_c.lock().unwrap().push(path.to_string());
                        let decoded = urlencoding::decode(enc).unwrap_or_default().into_owned();
                        tags_c.lock().unwrap().retain(|t| t["name"].as_str() != Some(decoded.as_str()));
                        ("204 No Content", String::new())
                    } else if method == "GET" && path.starts_with("/api/v4/projects/404/repository/tags") {
                        ("200 OK", Value::Array(tags_c.lock().unwrap().clone()).to_string())
                    } else {
                        ("200 OK", "[]".to_string())
                    };
                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                });
            }
        });
        (addr, task)
    });

    cx.update(init_app);
    let (window, shell) = cx.update(|cx| {
        let host = HostAuth {
            hostname: "gitlab.example.com".into(),
            api_host: format!("127.0.0.1:{}", addr.port()),
            api_protocol: "http".into(),
            token: "glpat-fixture".into(),
            user: Some("alice".into()),
        };
        let state = cx.new(|_| {
            let mut s = AppState::from_parts(vec![host.clone()], Some(host), vec![sample_project()], Prefs::default(), "Ready");
            s.offline_mode = false;
            s
        });
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1440.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open headless shell")
    });

    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| {
            s.select_project_on_screen(proj, Screen::Tags, cx);
            let tid = s.active_tab_id;
            s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_REPORTER, false), cx);
        });
    })
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let ready = cx
            .update_window(window, |_, win, cx| shell.update(cx, |s, cx| s.ensure_tags_view(win, cx)).read(cx).tags_count() == 2)
            .unwrap();
        if ready { break; }
        assert!(Instant::now() < deadline, "timed out waiting for initial tags");
        std::thread::sleep(Duration::from_millis(15));
    }

    // 1. Reporter: Download dropdown visible, Delete buttons hidden.
    cx.update_window(window, |_, win, cx| {
        win.render_frame(cx);
        assert!(win.find("tag-download-0").visible());
        assert!(win.try_find("tag-delete-0").is_none());
        assert!(win.try_find("tag-delete-1").is_none());

        // 2. Developer: protected tag delete is disabled; normal tag delete opens simple modal and deletes.
        let state = shell.read(cx).state().clone();
        state.update(cx, |s, cx| {
            let tid = s.active_tab_id;
            s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_DEVELOPER, false), cx);
        });
        win.render_frame(cx);
        assert!(win.find("tag-delete-0").visible());
        assert!(win.find("tag-delete-1").visible());

        win.click("tag-delete-0", cx);
        win.render_frame(cx);
        assert!(!win.has_active_dialog(cx), "Developer must not open delete dialog on protected tag");

        win.click("tag-delete-1", cx);
        win.render_frame(cx);
        assert!(win.has_active_dialog(cx));
        assert!(win.try_find("delete-tag-input-wrap").is_none());
        win.click("delete-tag-confirm", cx);
        win.render_frame(cx);
    })
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let done = cx
            .update_window(window, |_, win, cx| shell.update(cx, |s, cx| s.ensure_tags_view(win, cx)).read(cx).tags_count() == 1)
            .unwrap();
        if done { break; }
        assert!(Instant::now() < deadline, "timed out waiting for unprotected tag deletion");
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(deleted_paths.lock().unwrap().as_slice(), &["/api/v4/projects/404/repository/tags/v1.0.0"]);

    // 3. Maintainer: protected tag requires exact confirmation text before DELETE fires.
    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        state.update(cx, |s, cx| {
            let tid = s.active_tab_id;
            s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_MAINTAINER, false), cx);
        });
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        win.render_frame(cx);
        win.click("tag-delete-0", cx);
        win.render_frame(cx);
        assert!(win.has_active_dialog(cx));
        assert!(win.find("delete-tag-input-wrap").visible());

        // Mismatched input keeps button disabled and does not close modal.
        view.update(cx, |v, cx| v.set_fixture_delete_confirm("release/v2.0", win, cx));
        win.render_frame(cx);
        win.click("delete-tag-confirm", cx);
        win.render_frame(cx);
        assert!(win.has_active_dialog(cx));

        // Exact tag name unlocks deletion.
        view.update(cx, |v, cx| v.set_fixture_delete_confirm("release/v2.0.0", win, cx));
        win.render_frame(cx);
        win.click("delete-tag-confirm", cx);
        win.render_frame(cx);
        assert!(!win.has_active_dialog(cx));
    })
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let done = cx
            .update_window(window, |_, win, cx| shell.update(cx, |s, cx| s.ensure_tags_view(win, cx)).read(cx).tags_count() == 0)
            .unwrap();
        if done { break; }
        assert!(Instant::now() < deadline, "timed out waiting for protected tag deletion");
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(
        deleted_paths.lock().unwrap().as_slice(),
        &[
            "/api/v4/projects/404/repository/tags/v1.0.0",
            "/api/v4/projects/404/repository/tags/release%2Fv2.0.0",
        ]
    );
    server_task.abort();
}

#[gpui_kit::test]
fn tags_download_dropdown_streams_zip_and_tar_gz_archives_to_disk(cx: &mut TestAppContext) {
    cx.background_executor.allow_parking();
    let requested: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let req_srv = Arc::clone(&requested);
    let (addr, server_task) = runtime_handle().block_on(async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else { break; };
                let req_c = Arc::clone(&req_srv);
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]);
                    let path = head.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("");
                    let (ctype, body): (&str, Vec<u8>) = if path == "/api/v4/projects/404/repository/archive.zip?sha=release%2Fv2.0.0" {
                        req_c.lock().unwrap().push(path.to_string());
                        ("application/zip", b"PK\x03\x04zip-bytes-v2".to_vec())
                    } else if path == "/api/v4/projects/404/repository/archive.tar.gz?sha=release%2Fv2.0.0" {
                        req_c.lock().unwrap().push(path.to_string());
                        ("application/gzip", b"\x1f\x8b\x08targz-bytes-v2".to_vec())
                    } else if path.starts_with("/api/v4/projects/404/repository/tags") {
                        ("application/json", json!([{"name":"release/v2.0.0","protected":false}]).to_string().into_bytes())
                    } else {
                        ("application/json", b"[]".to_vec())
                    };
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes()).await;
                    let _ = stream.write_all(&body).await;
                });
            }
        });
        (addr, task)
    });

    let tmp_dir = std::env::temp_dir().join(format!("glab-tag-dl-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).expect("create temp dir");

    cx.update(init_app);
    let (window, shell) = cx.update(|cx| {
        let host = HostAuth {
            hostname: "gitlab.example.com".into(),
            api_host: format!("127.0.0.1:{}", addr.port()),
            api_protocol: "http".into(),
            token: "glpat-fixture".into(),
            user: Some("alice".into()),
        };
        let state = cx.new(|_| {
            let mut s = AppState::from_parts(vec![host.clone()], Some(host), vec![sample_project()], Prefs::default(), "Ready");
            s.offline_mode = false;
            s
        });
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1440.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open headless shell")
    });

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project_on_screen(proj, Screen::Tags, cx));
        let view = shell.update(cx, |s, cx| s.ensure_tags_view(win, cx));
        view.update(cx, |v, _| v.set_fixture_download_dir(tmp_dir.clone()));
    })
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        let ready = cx
            .update_window(window, |_, win, cx| shell.update(cx, |s, cx| s.ensure_tags_view(win, cx)).read(cx).tags_count() == 1)
            .unwrap();
        if ready { break; }
        assert!(Instant::now() < deadline, "timed out waiting for tag row");
        std::thread::sleep(Duration::from_millis(15));
    }

    // Open Download dropdown, verify all 4 GitLab formats, and download .zip.
    cx.update_window(window, |_, win, cx| {
        win.render_frame(cx);
        win.click("tag-download-0", cx);
        win.render_frame(cx);
        assert!(win.find("tag-dl-0-zip").visible());
        assert!(win.find("tag-dl-0-tar.gz").visible());
        assert!(win.find("tag-dl-0-tar.bz2").visible());
        assert!(win.find("tag-dl-0-tar").visible());
        win.click("tag-dl-0-zip", cx);
        win.render_frame(cx);
    })
    .unwrap();

    let zip_path = tmp_dir.join("demo-api-release-v2.0.0.zip");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        if zip_path.exists() { break; }
        assert!(Instant::now() < deadline, "timed out waiting for zip download");
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(std::fs::read(&zip_path).unwrap(), b"PK\x03\x04zip-bytes-v2");

    // Reopen dropdown and download .tar.gz.
    cx.update_window(window, |_, win, cx| {
        win.render_frame(cx);
        win.click("tag-download-0", cx);
        win.render_frame(cx);
        win.click("tag-dl-0-tar.gz", cx);
        win.render_frame(cx);
    })
    .unwrap();

    let targz_path = tmp_dir.join("demo-api-release-v2.0.0.tar.gz");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        cx.run_until_parked();
        if targz_path.exists() { break; }
        assert!(Instant::now() < deadline, "timed out waiting for tar.gz download");
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(std::fs::read(&targz_path).unwrap(), b"\x1f\x8b\x08targz-bytes-v2");
    assert_eq!(
        requested.lock().unwrap().as_slice(),
        &[
            "/api/v4/projects/404/repository/archive.zip?sha=release%2Fv2.0.0",
            "/api/v4/projects/404/repository/archive.tar.gz?sha=release%2Fv2.0.0",
        ]
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
    server_task.abort();
}
