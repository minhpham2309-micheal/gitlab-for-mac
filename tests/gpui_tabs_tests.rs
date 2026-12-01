use gpui_kit::{
    component::{diff::DiffMode, WindowExt as _},
    px, size,
    test::TestWindowExt as _,
    AppContext as _, Bounds, Focusable as _, SharedString, TestAppContext, WindowBounds,
    WindowOptions,
};

use gitlab_for_mac::config::HostAuth;
use gitlab_for_mac::gitlab::{
    Group, Job, MergeRequest, MrApprovals, MrListCounts, Pipeline, Project,
    ProjectPermissions, RepoBlob, RepoBlobKind, RepoTreeEntry, User, ACCESS_MAINTAINER,
};
use gitlab_for_mac::gpui_app::{
    actions::{
        AddAccount, CloseTab, MergeMrAction, NavBack, NavForward, NewTab, NextTab, OpenFindFile,
        PrevTab, RefreshScreen, ReopenClosedTab, SelectLastTab, SelectTab1, SelectTab2, SelectTab3,
        SignOut, ToggleTheme,
    },
    init_app,
    nav_history::NavTarget,
    repo_cache::{CachedTree, RepoCache},
    shell::AppShell,
    state::AppState,
    tab_views::MAX_LIVE_TAB_VIEWS,
};
use gitlab_for_mac::nav::Screen;
use gitlab_for_mac::prefs::{host_session_key, Prefs};

fn sample_hosts() -> Vec<HostAuth> {
    vec![
        HostAuth {
            hostname: "gitlab.example.com".into(),
            api_host: "gitlab.example.com".into(),
            api_protocol: "https".into(),
            token: "glpat-fixture".into(),
            user: Some("alice".into()),
        },
        HostAuth {
            hostname: "code.internal.test".into(),
            api_host: "code.internal.test".into(),
            api_protocol: "https".into(),
            token: "glpat-fixture".into(),
            user: Some("bob".into()),
        },
    ]
}

fn sample_project(id: u64, name: &str, ns: &str) -> Project {
    Project {
        id,
        name: name.into(),
        path_with_namespace: format!("{ns}/{name}"),
        default_branch: Some("main".into()),
        web_url: format!("https://gitlab.example.com/{ns}/{name}"),
        last_activity_at: Some("2026-12-01T00:00:00Z".into()),
        star_count: 5,
        avatar_url: None,
    }
}

fn sample_mr(iid: u64, title: &str, checking: bool) -> MergeRequest {
    serde_json::from_value(serde_json::json!({
        "id": 9000 + iid,
        "iid": iid,
        "title": title,
        "state": "opened",
        "source_branch": format!("feat/mr-{iid}"),
        "target_branch": "main",
        "web_url": format!("https://gitlab.example.com/acme/repo-a/-/merge_requests/{iid}"),
        "merge_status": if checking { "checking" } else { "can_be_merged" },
        "detailed_merge_status": if checking { "checking" } else { "mergeable" },
        "has_conflicts": false,
        "blocking_discussions_resolved": true,
        "user": { "can_merge": true }
    }))
    .expect("deserialize fixture MR")
}

fn sample_pipeline(id: u64, status: &str) -> Pipeline {
    Pipeline {
        id,
        iid: Some(id),
        status: status.into(),
        git_ref: "main".into(),
        sha: "aaaa111122223333".into(),
        web_url: format!("https://gitlab.example.com/acme/repo-a/-/pipelines/{id}"),
        created_at: Some("2026-12-01T00:00:00Z".into()),
        updated_at: Some("2026-12-01T00:01:00Z".into()),
        source: Some("push".into()),
    }
}

fn mount_tabs_shell(
    cx: &mut TestAppContext,
    hosts: Vec<HostAuth>,
    projects: Vec<Project>,
    prefs: Prefs,
) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<AppShell>) {
    cx.update(init_app);
    cx.update(|cx| {
        let active = hosts.first().cloned();
        let saved = hosts.clone();
        let state = cx.new(|_| {
            let mut st = AppState::from_parts(hosts, active, projects, prefs, "Ready");
            st.auth.saved_hosts = saved;
            st.current_user = Some(User {
                id: 7,
                username: "alice".into(),
                name: "Alice Dev".into(),
                avatar_url: None,
            });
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

#[gpui_kit::test]
fn multi_repo_open_dedup_stray_blank_close_and_history_reset(cx: &mut TestAppContext) {
    let repo_a = sample_project(101, "repo-a", "acme");
    let repo_b = sample_project(102, "repo-b", "acme");
    let (window, shell) = mount_tabs_shell(cx, sample_hosts(), vec![repo_a.clone(), repo_b.clone()], Prefs::default());

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).tabs.len(), 1);
        assert!(state.read(cx).active_tab().is_blank_launcher());

        // Opening Repo A binds into blank launcher and resets history so Back doesn't go to Projects.
        state.update(cx, |s, cx| s.select_project(repo_a.clone(), cx));
        assert_eq!(state.read(cx).tabs.len(), 1);
        let tab_a = state.read(cx).active_tab_id;
        assert_eq!(state.read(cx).active_tab().project_id(), Some(101));
        assert!(!state.read(cx).can_go_back());

        // Push a subdir, go back once -> stops at Overview root.
        state.update(cx, |s, cx| s.record_overview_dir("main".into(), "src".into(), cx));
        assert!(state.read(cx).can_go_back());
        state.update(cx, |s, cx| s.go_back(cx));
        assert!(!state.read(cx).can_go_back());
        assert_eq!(state.read(cx).active_tab().screen, Screen::ProjectOverview);

        // Opening Repo B creates Tab 2 without displacing Tab 1.
        state.update(cx, |s, cx| s.select_project(repo_b.clone(), cx));
        assert_eq!(state.read(cx).tabs.len(), 2);
        let tab_b = state.read(cx).active_tab_id;
        assert_ne!(tab_a, tab_b);
        assert_eq!(state.read(cx).tab(tab_a).unwrap().project_id(), Some(101));
        assert_eq!(state.read(cx).tab(tab_b).unwrap().project_id(), Some(102));

        // Re-opening Repo A from Tab 2 focuses Tab 1 without creating a duplicate.
        state.update(cx, |s, cx| s.select_project(repo_a.clone(), cx));
        assert_eq!(state.read(cx).tabs.len(), 2);
        assert_eq!(state.read(cx).active_tab_id, tab_a);

        // Opening Repo A from a fresh blank '+' tab focuses Tab 1 and auto-closes the stray blank tab.
        let blank_id = state.update(cx, |s, cx| s.open_new_tab(cx));
        assert_eq!(state.read(cx).tabs.len(), 3);
        assert_eq!(state.read(cx).active_tab_id, blank_id);
        state.update(cx, |s, cx| s.select_project(repo_a.clone(), cx));
        assert_eq!(state.read(cx).tabs.len(), 2);
        assert_eq!(state.read(cx).active_tab_id, tab_a);
        assert!(state.read(cx).tab(blank_id).is_none());
        win.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn tab_state_preservation_lazy_mount_safety_and_per_tab_groups(cx: &mut TestAppContext) {
    let repo_a = sample_project(201, "repo-a", "acme");
    let repo_b = sample_project(202, "repo-b", "acme");
    let (window, shell) = mount_tabs_shell(cx, sample_hosts(), vec![repo_a.clone(), repo_b.clone()], Prefs::default());

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        // Pre-warm RepoCache before mounting ProjectOverviewView -> verifies zero GPUI re-entrancy panic.
        let cache = cx.global::<RepoCache>().clone();
        let origin = state.read(cx).gitlab.as_ref().unwrap().origin().ascii_serialization();
        let cache_gen = cache.generation();
        cache.insert_tree(cache_gen, &origin, 201, "main", "", CachedTree {
            entries: vec![RepoTreeEntry {
                id: "b1".into(), name: "README.md".into(), entry_type: "blob".into(),
                path: "README.md".into(), mode: "100644".into(), last_commit: None,
            }],
            commits_hydrated: true,
            server_supports_commits: true,
        });
        state.update(cx, |s, cx| s.select_project(repo_a.clone(), cx));
        win.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();

    let (tab_a, tab_b) = cx
        .update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();
            let tab_a = state.read(cx).active_tab_id;

            // Tab A -> MergeRequests: Split diff, fixture MR !42, unsent comment draft.
            state.update(cx, |s, cx| s.set_screen(Screen::MergeRequests, cx));
            let mr = sample_mr(42, "feat: browser tabs", false);
            let mrs_a = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
            mrs_a.update(cx, |v, cx| {
                v.toggle_diff_mode(cx);
                v.set_fixture_data(
                    vec![mr.clone()], MrListCounts::default(), Some(mr), vec![], vec![],
                    vec![], vec![], vec![], None, vec![], vec![], cx,
                );
                v.set_fixture_comment_draft("Draft review comment", win, cx);
            });
            state.update(cx, |s, cx| s.record_mr_detail(42, cx));
            assert_eq!(mrs_a.read(cx).diff_mode(cx), DiffMode::Split);
            assert!(mrs_a.read(cx).has_unsent_draft(cx));

            // Tab A -> Pipelines: visible == true immediately on lazy mount; store fixture log lines.
            state.update(cx, |s, cx| s.set_screen(Screen::Pipelines, cx));
            let pipes_a = shell.update(cx, |s, cx| s.ensure_pipelines_view(win, cx));
            assert!(pipes_a.read(cx).is_visible());
            pipes_a.update(cx, |v, cx| v.set_fixture_log_chunk("step 1 ok\nstep 2 ok\n", cx));
            assert!(pipes_a.read(cx).log_line_count() >= 2);

            // Tab A -> Groups path "acme/backend".
            state.update(cx, |s, cx| s.open_group(Some("acme/backend".into()), cx));
            let groups_a = shell.update(cx, |s, cx| s.ensure_groups_view(win, cx));
            groups_a.update(cx, |v, cx| {
                v.set_fixture_data(
                    Some(Group { id: 10, name: "backend".into(), path: "backend".into(), full_name: "acme / backend".into(), full_path: "acme/backend".into(), web_url: "https://gitlab.example.com/acme/backend".into(), description: None, visibility: None, avatar_url: None, parent_id: None, created_at: None, marked_for_deletion_on: None }),
                    vec![], vec![], Default::default(), cx,
                );
            });
            win.render_frame(cx);

            // Open Repo B (Tab B): separate Repository blob and Groups path "acme/frontend".
            state.update(cx, |s, cx| s.select_project_on_screen(repo_b.clone(), Screen::Repository, cx));
            let tab_b = state.read(cx).active_tab_id;
            let repo_view_b = shell.update(cx, |s, cx| s.ensure_repo_view(win, cx));
            repo_view_b.update(cx, |v, cx| {
                v.set_fixture_blob("README.md".into(), RepoBlob { sha: Some("sha1".into()), size_bytes: 5, kind: RepoBlobKind::Text("hello".into()) }, None, win, cx);
            });
            state.update(cx, |s, cx| s.open_group(Some("acme/frontend".into()), cx));
            win.render_frame(cx);
            assert_eq!(state.read(cx).active_tab().active_group_path.as_deref(), Some("acme/frontend"));
            (tab_a, tab_b)
        })
        .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        // Switch back to Tab A: opening Repo B from Tab A's Groups overlay restored Tab A to Pipelines
        // while preserving Tab A's separate Groups path ("acme/backend") vs Tab B ("acme/frontend").
        state.update(cx, |s, cx| s.activate_tab(tab_a, cx));
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().screen, Screen::Pipelines);
        assert_eq!(state.read(cx).active_tab().active_group_path.as_deref(), Some("acme/backend"));
        assert_eq!(state.read(cx).tab(tab_b).unwrap().active_group_path.as_deref(), Some("acme/frontend"));
        let pipes_a = shell.update(cx, |s, cx| s.ensure_pipelines_view(win, cx));
        assert!(pipes_a.read(cx).is_visible());
        assert!(pipes_a.read(cx).log_line_count() >= 2);

        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.render_frame(cx);
        // Back in Tab A returns to MergeRequests without touching Tab B.
        win.dispatch_action(Box::new(NavBack), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().screen, Screen::MergeRequests);
        let mrs_a = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
        assert_eq!(mrs_a.read(cx).diff_mode(cx), DiffMode::Split);
        assert_eq!(mrs_a.read(cx).selected_iid(), Some(42));
        assert!(mrs_a.read(cx).has_unsent_draft(cx));
        win.dispatch_action(Box::new(NavForward), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().screen, Screen::Pipelines);
    })
    .unwrap();
}

#[gpui_kit::test]
fn host_scoped_tab_sessions_owner_isolation_and_remove_account_cleanup(cx: &mut TestAppContext) {
    let repo_a = sample_project(301, "repo-a", "acme");
    let repo_b = sample_project(302, "repo-b", "acme");
    let repo_c = sample_project(303, "repo-c", "corp");
    let hosts = sample_hosts();
    let host1_key = host_session_key(&hosts[0]);
    let (window, shell) = mount_tabs_shell(cx, hosts.clone(), vec![repo_a.clone(), repo_b.clone()], Prefs::default());

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        state.update(cx, |s, cx| {
            s.select_project_on_screen(repo_a.clone(), Screen::MergeRequests, cx);
            s.record_mr_detail(42, cx);
            s.select_project_on_screen(repo_b.clone(), Screen::Pipelines, cx);
        });
        win.render_frame(cx);
        assert_eq!(state.read(cx).tabs.len(), 2);
        assert!(shell.read(cx).tab_view_pool_len() > 0);
        let h_ep = state.read(cx).host_epoch;

        // Switch to Host 2 -> Host 1 tabs hidden, Host 2 clean, TabViewPool cleared.
        state.update(cx, |s, cx| s.select_host("code.internal.test", cx));
        assert!(state.read(cx).host_epoch > h_ep);
        assert_eq!(state.read(cx).tabs.len(), 1);
        assert!(state.read(cx).active_tab().project.is_none());
        assert_eq!(state.read(cx).active_tab().screen, Screen::Projects);
        assert!(state.read(cx).prefs.host_tabs.contains_key(&host1_key));
        win.render_frame(cx);
        assert_eq!(shell.read(cx).tab_view_pool_len(), 0);

        // Open Repo C on Host 2.
        state.update(cx, |s, cx| s.select_project(repo_c.clone(), cx));
        assert_eq!(state.read(cx).active_tab().project_id(), Some(303));

        // Switch back to Host 1 -> 2 pending_restore tabs reappear with Repo B active.
        state.update(cx, |s, cx| s.select_host("gitlab.example.com", cx));
        assert_eq!(state.read(cx).tabs.len(), 2);
        assert_eq!(state.read(cx).active_tab().project_id(), Some(302));
        assert!(state.read(cx).active_tab().pending_restore.is_some());
        win.render_frame(cx);
        assert!(win.find("tab-restoring-placeholder").visible());

        // Early switch away BEFORE hydration must preserve pending_restore tabs on Host 1.
        state.update(cx, |s, cx| s.select_host("code.internal.test", cx));
        state.update(cx, |s, cx| s.select_host("gitlab.example.com", cx));
        assert_eq!(state.read(cx).tabs.len(), 2);
        assert_eq!(state.read(cx).tabs[0].project_id(), Some(301));
        assert_eq!(state.read(cx).tabs[1].project_id(), Some(302));
        assert_eq!(state.read(cx).active_tab().project_id(), Some(302));

        // Hydrate from fetched projects list -> both tabs become live & Tab 0 preserves MrDetail(42).
        state.update(cx, |s, cx| {
            s.projects = vec![repo_a.clone(), repo_b.clone()];
            s.hydrate_restored_tabs_from_projects(cx);
        });
        assert!(state.read(cx).tabs.iter().all(|t| t.pending_restore.is_none() && t.project.is_some()));
        assert_eq!(state.read(cx).tabs[0].history.current().target, NavTarget::MrDetail { iid: 42 });

        // Owner mismatch: different user ("charlie") on same host must NOT restore alice's tabs.
        state.update(cx, |s, cx| {
            s.hosts[0].user = Some("charlie".into());
            s.select_host("code.internal.test", cx);
            s.select_host("gitlab.example.com", cx);
        });
        assert_eq!(state.read(cx).tabs.len(), 1);
        assert!(state.read(cx).active_tab().is_blank_launcher());

        // Restore alice's user and re-seed saved tabs for remove_saved_account tests.
        state.update(cx, |s, cx| {
            s.hosts[0].user = Some("alice".into());
            s.select_host("code.internal.test", cx);
            s.select_host("gitlab.example.com", cx);
            s.select_project(repo_a.clone(), cx);
            s.select_host("code.internal.test", cx);
        });
        assert!(state.read(cx).prefs.host_tabs.contains_key(&host1_key));

        // Removing an INACTIVE saved host deletes its host_tabs entry immediately.
        state.update(cx, |s, _| {
            s.prefs.host_tabs.remove(&host1_key);
        });
        // Re-seed via active host switch and test remove_saved_account directly for both inactive & active.
        state.update(cx, |s, cx| {
            s.select_host("gitlab.example.com", cx);
            s.select_project(repo_a.clone(), cx);
            s.select_host("code.internal.test", cx);
        });
        assert!(state.read(cx).prefs.host_tabs.contains_key(&host1_key));
        // Inactive removal via state_auth::remove_saved_account (non-persisting prefs in test).
        // Simulate saved_hosts containing host1 and call remove_saved_account while host2 is active.
        state.update(cx, |s, cx| {
            s.auth.saved_hosts = hosts.clone();
            s.remove_saved_account("gitlab.example.com", cx);
        });
        assert!(!state.read(cx).prefs.host_tabs.contains_key(&host1_key));

        // Active removal: host2 is active with repo_c open -> remove_saved_account must NOT resurrect host_tabs!
        let host2_key = host_session_key(&hosts[1]);
        state.update(cx, |s, cx| {
            s.select_project(repo_c.clone(), cx);
            assert!(s.prefs.host_tabs.contains_key(&host2_key));
            s.remove_saved_account("code.internal.test", cx);
        });
        assert!(!state.read(cx).is_authenticated());
        assert!(!state.read(cx).prefs.host_tabs.contains_key(&host2_key));
    })
    .unwrap();
}

#[gpui_kit::test]
fn browser_shortcuts_login_gating_focus_recovery_and_find_file_scope(cx: &mut TestAppContext) {
    let projects = vec![
        sample_project(401, "alpha", "acme"),
        sample_project(402, "beta", "acme"),
        sample_project(403, "gamma", "acme"),
    ];
    let (window, shell) = mount_tabs_shell(cx, sample_hosts(), projects.clone(), Prefs::default());

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        for p in &projects {
            state.update(cx, |s, cx| s.select_project(p.clone(), cx));
        }
        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).tabs.len(), 3);

        // Cmd+T opens new blank tab; Cmd+1..Cmd+3 & Cmd+9 & Ctrl+Tab / Ctrl+Shift+Tab switch tabs.
        win.dispatch_action(Box::new(NewTab), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).tabs.len(), 4);
        assert!(state.read(cx).active_tab().is_blank_launcher());

        win.dispatch_action(Box::new(SelectTab1), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().project_id(), Some(401));
        win.dispatch_action(Box::new(SelectTab2), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().project_id(), Some(402));
        win.dispatch_action(Box::new(NextTab), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().project_id(), Some(403));
        win.dispatch_action(Box::new(PrevTab), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().project_id(), Some(402));
        win.dispatch_action(Box::new(SelectLastTab), cx);
    })
    .unwrap();
    cx.run_until_parked();

    // Consecutive CloseTab (Cmd+W) verifies focus recovery and last-tab blank launcher fallback.
    cx.update_window(window, |_, win, cx| {
        assert!(shell.read(cx).state().read(cx).active_tab().is_blank_launcher());
        win.dispatch_action(Box::new(CloseTab), cx); // closes blank tab (4 -> 3)
        win.dispatch_action(Box::new(CloseTab), cx); // closes gamma (3 -> 2)
        win.dispatch_action(Box::new(CloseTab), cx); // closes beta (2 -> 1)
        win.dispatch_action(Box::new(CloseTab), cx); // closes alpha -> blank launcher (1)
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).tabs.len(), 1);
        assert!(state.read(cx).active_tab().is_blank_launcher());
        assert_eq!(state.read(cx).closed_tabs.len(), 3);

        // ReopenClosedTab (Cmd+Shift+T) restores alpha, then beta.
        win.dispatch_action(Box::new(ReopenClosedTab), cx);
        win.dispatch_action(Box::new(ReopenClosedTab), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).tabs.len(), 2);
        assert_eq!(state.read(cx).active_tab().project_id(), Some(402));

        // OpenFindFile (Cmd+O) stays open across unrelated TabsChanged and closes on TabActiveChanged.
        win.dispatch_action(Box::new(OpenFindFile), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        assert!(shell.read(cx).is_find_file_open(cx));
        // Unrelated background TabsChanged must NOT close FindFileModal.
        state.update(cx, |_, cx| cx.emit(gitlab_for_mac::gpui_app::state::AppEvent::TabsChanged));
        assert!(shell.read(cx).is_find_file_open(cx));
        // Switching tabs DOES close FindFileModal.
        state.update(cx, |s, cx| s.select_tab_by_index(0, cx));
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        assert!(!shell.read(cx).is_find_file_open(cx));
        // Login / adding_account gating: tab shortcuts MUST be inert while adding_account or signed out.
        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.dispatch_action(Box::new(AddAccount), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert!(!state.read(cx).is_authenticated());
        let tabs_before = state.read(cx).tabs.len();
        let active_before = state.read(cx).active_tab_id;
        win.render_frame(cx);
        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.dispatch_action(Box::new(NewTab), cx);
        win.dispatch_action(Box::new(CloseTab), cx);
        win.dispatch_action(Box::new(ReopenClosedTab), cx);
        win.dispatch_action(Box::new(SelectTab3), cx);
        assert_eq!(state.read(cx).tabs.len(), tabs_before);
        assert_eq!(state.read(cx).active_tab_id, active_before);

        state.update(cx, |s, cx| s.cancel_add_account(cx));
        win.render_frame(cx);
        win.dispatch_action(Box::new(SignOut), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert!(!state.read(cx).is_authenticated());
        assert_eq!(shell.read(cx).tab_view_pool_len(), 0);
        win.render_frame(cx);
        win.dispatch_action(Box::new(NewTab), cx);
        assert_eq!(state.read(cx).tabs.len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn hidden_tab_polling_pause_cross_tab_isolation_and_busy_cleanup(cx: &mut TestAppContext) {
    let repo_a = sample_project(501, "repo-a", "acme");
    let repo_b = sample_project(502, "repo-b", "acme");
    let loopback_host = HostAuth {
        hostname: "127.0.0.1:1".into(),
        api_host: "127.0.0.1:1".into(),
        api_protocol: "http".into(),
        token: "glpat-fixture".into(),
        user: Some("alice".into()),
    };
    let (window, shell) = mount_tabs_shell(cx, vec![loopback_host], vec![repo_a.clone(), repo_b.clone()], Prefs::default());

    let (tab_a, pipes_a) = cx
        .update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();
            // Keep offline_mode=true during select_project so refresh_tab_counts does not spawn Tokio.
            state.update(cx, |s, cx| {
                s.select_project_on_screen(repo_a.clone(), Screen::Pipelines, cx);
            });
            let tab_a = state.read(cx).active_tab_id;
            let pipes_a = shell.update(cx, |s, cx| s.ensure_pipelines_view(win, cx));
            pipes_a.update(cx, |v, cx| {
                v.set_fixture_gitlab_pipelines(
                    vec![sample_pipeline(777, "running")],
                    Some(sample_pipeline(777, "running")),
                    vec![Job {
                        id: 99, name: "build".into(), status: "running".into(), stage: "build".into(),
                        web_url: "http://127.0.0.1:1/jobs/99".into(), duration: None,
                        started_at: None, finished_at: None, allow_failure: None,
                    }],
                    cx,
                );
                v.set_fixture_log_chunk("compiling...\nrunning tests...\n", cx);
            });
            // Allow GPUI-timer ci_poll_task to arm during deferred bootstrap_on_mount (no Tokio spawned).
            state.update(cx, |s, _| s.offline_mode = false);
            (tab_a, pipes_a)
        })
        .unwrap();
    cx.run_until_parked();

    let tab_b = cx
        .update_window(window, |_, _, cx| {
            let state = shell.read(cx).state().clone();
            assert!(pipes_a.read(cx).is_visible());
            assert!(pipes_a.read(cx).has_active_pollers());
            assert!(pipes_a.read(cx).log_line_count() >= 2);

            // Switching to Tab B pauses PipelinesView pollers on Tab A without losing log lines.
            state.update(cx, |s, cx| {
                s.offline_mode = true;
                s.select_project(repo_b.clone(), cx);
            });
            let tab_b = state.read(cx).active_tab_id;
            assert_ne!(tab_a, tab_b);
            tab_b
        })
        .unwrap();
    cx.run_until_parked();

    let mrs_a = cx
        .update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();
            assert!(!pipes_a.read(cx).is_visible());
            assert!(!pipes_a.read(cx).has_active_pollers());
            assert!(pipes_a.read(cx).log_line_count() >= 2);

            // Switch back to Tab A -> MergeRequests with merge_status="checking" triggers recheck_task.
            state.update(cx, |s, cx| {
                s.activate_tab(tab_a, cx);
                s.set_screen(Screen::MergeRequests, cx);
            });
            let mrs = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
            let mr_checking = sample_mr(88, "checking mr", true);
            mrs.update(cx, |v, cx| {
                v.set_fixture_data(
                    vec![mr_checking.clone()], MrListCounts::default(), Some(mr_checking),
                    vec![], vec![], vec![], vec![], vec![], None, vec![], vec![], cx,
                );
            });
            // Toggle via Overview -> MergeRequests with offline_mode=false to arm GPUI-timer recheck_task.
            state.update(cx, |s, cx| {
                s.set_screen(Screen::ProjectOverview, cx);
                s.offline_mode = false;
                s.set_screen(Screen::MergeRequests, cx);
            });
            mrs
        })
        .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        assert!(mrs_a.read(cx).has_active_pollers());

        // Switching to Tab B pauses MR recheck_task on Tab A too!
        state.update(cx, |s, cx| {
            s.offline_mode = true;
            s.activate_tab(tab_b, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert!(!mrs_a.read(cx).has_active_pollers());

        // Cross-tab permission & command isolation: setting perms for Tab A never mutates Tab B.
        state.update(cx, |s, cx| {
            s.set_project_permissions_for_tab(tab_a, ProjectPermissions::with_level(ACCESS_MAINTAINER, false), cx);
        });
        assert!(state.read(cx).tab(tab_a).unwrap().project_permissions.can_run_pipelines());
        assert!(!state.read(cx).tab(tab_b).unwrap().project_permissions.can_run_pipelines());

        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.render_frame(cx);
        win.dispatch_action(Box::new(RefreshScreen), cx);

        // Closing a busy tab never leaves AppState::is_busy() stuck on Tab B.
        state.update(cx, |s, cx| {
            s.activate_tab(tab_a, cx);
            s.set_tab_busy(tab_a, true, cx);
        });
        assert!(state.read(cx).is_busy());
        state.update(cx, |s, cx| s.close_tab(tab_a, cx));
        assert_eq!(state.read(cx).active_tab_id, tab_b);
        assert!(!state.read(cx).is_busy());
    })
    .unwrap();
}

#[gpui_kit::test]
fn lru_eviction_cap_draft_protection_summary_reset_and_rehydration(cx: &mut TestAppContext) {
    let total = MAX_LIVE_TAB_VIEWS + 2;
    let projects: Vec<Project> = (1..=total as u64)
        .map(|i| sample_project(600 + i, &format!("repo-{i}"), "acme"))
        .collect();
    let (window, shell) = mount_tabs_shell(cx, sample_hosts(), projects.clone(), Prefs::default());

    let (tab1, tab2) = cx
        .update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();

            // Tab 1: MR screen with an unsent comment draft -> protected from LRU eviction.
            state.update(cx, |s, cx| s.select_project_on_screen(projects[0].clone(), Screen::MergeRequests, cx));
            let tab1 = state.read(cx).active_tab_id;
            let mrs1 = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
            mrs1.update(cx, |v, cx| v.set_fixture_comment_draft("Unsent draft must survive", win, cx));
            assert!(mrs1.read(cx).has_unsent_draft(cx));

            // Tab 2: oldest draft-free tab; seed stale summary flags to verify clear_tab_summary_on_evict.
            state.update(cx, |s, cx| s.select_project_on_screen(projects[1].clone(), Screen::ProjectOverview, cx));
            let tab2 = state.read(cx).active_tab_id;
            let _ = shell.update(cx, |s, cx| s.ensure_overview_view(win, cx));
            state.update(cx, |s, _| {
                let sum = &mut s.tab_mut(tab2).unwrap().summary;
                sum.can_merge_mr = true;
                sum.following_log = true;
            });

            // Open remaining 8 tabs (total = 10 > MAX_LIVE_TAB_VIEWS = 8).
            for proj in &projects[2..] {
                state.update(cx, |s, cx| s.select_project_on_screen(proj.clone(), Screen::ProjectOverview, cx));
                win.render_frame(cx);
                assert!(
                    shell.read(cx).tab_view_pool_len() <= MAX_LIVE_TAB_VIEWS,
                    "TabViewPool exceeded cap {}: len={}",
                    MAX_LIVE_TAB_VIEWS,
                    shell.read(cx).tab_view_pool_len()
                );
            }
            (tab1, tab2)
        })
        .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(shell.read(cx).tab_view_pool_len(), MAX_LIVE_TAB_VIEWS);
        // Tab 1 with unsent MR draft was spared; older draft-free Tab 2 was evicted.
        assert!(shell.read(cx).has_tab_views_for(tab1), "draft-bearing tab must be spared from LRU eviction");
        assert!(!shell.read(cx).has_tab_views_for(tab2), "oldest draft-free tab should be evicted");

        // Evicted Tab 2 had its stale summary cleared while retaining its project web_url.
        let sum2 = &state.read(cx).tab(tab2).unwrap().summary;
        assert!(!sum2.can_merge_mr);
        assert!(!sum2.following_log);
        assert_eq!(sum2.active_web_url.as_deref(), Some("https://gitlab.example.com/acme/repo-2"));

        // Switching back to evicted Tab 2 seamlessly rehydrates its view while staying <= 8.
        state.update(cx, |s, cx| s.activate_tab(tab2, cx));
        win.render_frame(cx);
        assert!(shell.read(cx).has_tab_views_for(tab2));
        assert!(shell.read(cx).tab_view_pool_len() <= MAX_LIVE_TAB_VIEWS);
    })
    .unwrap();
}

#[gpui_kit::test]
fn cross_tab_destructive_confirm_guard_shell_and_view_dialogs(cx: &mut TestAppContext) {
    let repo_a = sample_project(701, "repo-a", "acme");
    let repo_b = sample_project(702, "repo-b", "acme");
    let (window, shell) = mount_tabs_shell(cx, sample_hosts(), vec![repo_a.clone(), repo_b.clone()], Prefs::default());

    let (tab1, tab2, h_ep, p_ep) = cx
        .update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();
            state.update(cx, |s, cx| {
                s.select_project_on_screen(repo_a.clone(), Screen::MergeRequests, cx);
                let tid = s.active_tab_id;
                s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_MAINTAINER, false), cx);
            });
            let tab1 = state.read(cx).active_tab_id;
            let (h_ep, p_ep) = (state.read(cx).host_epoch, state.read(cx).tab(tab1).unwrap().project_epoch);

            let mr = sample_mr(42, "feat: merge guard", false);
            let mrs = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
            mrs.update(cx, |v, cx| {
                v.set_fixture_data(
                    vec![mr.clone()], MrListCounts::default(), Some(mr), vec![], vec![],
                    vec![], vec![], vec![],
                    Some(MrApprovals { user_can_approve: true, ..MrApprovals::default() }),
                    vec![], vec![], cx,
                );
            });

            // Open Repo B in Tab 2, then return to Tab 1.
            state.update(cx, |s, cx| s.select_project(repo_b.clone(), cx));
            let tab2 = state.read(cx).active_tab_id;
            state.update(cx, |s, cx| s.activate_tab(tab1, cx));
            let focus = shell.read(cx).focus_handle(cx);
            win.focus(&focus, cx);
            win.render_frame(cx);

            // 1. Shell confirm_cmd via MergeMrAction opens alert dialog.
            win.dispatch_action(Box::new(MergeMrAction), cx);
            (tab1, tab2, h_ep, p_ep)
        })
        .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert!(win.has_active_dialog(cx));
        assert!(state.read(cx).is_confirm_context_valid(h_ep, tab1, p_ep, Screen::MergeRequests));

        // Switching to Tab 2 auto-closes open dialogs AND invalidates Tab 1's confirm context.
        state.update(cx, |s, cx| s.activate_tab(tab2, cx));
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert!(!win.has_active_dialog(cx), "switching tabs must close open confirm dialogs");
        assert!(!state.read(cx).is_confirm_context_valid(h_ep, tab1, p_ep, Screen::MergeRequests));

        // 2. View-owned dialog via MR Merge button in mr/mutations.rs.
        state.update(cx, |s, cx| s.activate_tab(tab1, cx));
        win.render_frame(cx);
        win.click("mr-widget-merge-btn", cx);
        assert!(win.has_active_dialog(cx));
        state.update(cx, |s, cx| s.activate_tab(tab2, cx));
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert!(!win.has_active_dialog(cx), "view-owned confirm dialog must close on tab switch");
        // Switching screen on Tab 1 also invalidates the confirm context.
        state.update(cx, |s, cx| {
            s.activate_tab(tab1, cx);
            s.set_screen(Screen::Issues, cx);
        });
        assert!(!state.read(cx).is_confirm_context_valid(h_ep, tab1, p_ep, Screen::MergeRequests));
    })
    .unwrap();
}

#[gpui_kit::test]
fn custom_flex_tabbar_rendering_and_click_interactions(cx: &mut TestAppContext) {
    let repo_a = sample_project(801, "alpha-api", "acme");
    let repo_b = sample_project(802, "beta-web", "acme");
    let (window, shell) = mount_tabs_shell(cx, sample_hosts(), vec![repo_a.clone(), repo_b.clone()], Prefs::default());

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        state.update(cx, |s, cx| {
            s.select_project(repo_a.clone(), cx);
            s.select_project(repo_b.clone(), cx);
        });
        let tab_a = state.read(cx).tabs[0].id;
        let tab_b = state.read(cx).tabs[1].id;
        assert_eq!(state.read(cx).active_tab_id, tab_b);

        // Render in Dark theme and verify tab strip elements.
        win.render_frame(cx);
        assert!(win.find("glab-tabbar").visible());
        assert!(win.find(SharedString::from(format!("tab-item-{}", tab_a.0))).visible());
        assert!(win.find(SharedString::from(format!("tab-item-{}", tab_b.0))).visible());
        assert!(win.find("tabbar-new-tab").visible());

        // Toggle Light theme and verify tab strip renders cleanly in Light theme too.
        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.dispatch_action(Box::new(ToggleTheme), cx);
        win.render_frame(cx);
        assert!(win.find("glab-tabbar").visible());

        // Click tab A -> activates Tab A.
        win.click(SharedString::from(format!("tab-item-{}", tab_a.0)), cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab_id, tab_a);

        // Click 'x' on INACTIVE Tab B -> closes Tab B WITHOUT activating Tab B first.
        win.click(SharedString::from(format!("tab-close-{}", tab_b.0)), cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).tabs.len(), 1);
        assert_eq!(state.read(cx).active_tab_id, tab_a);
        assert!(state.read(cx).tab(tab_b).is_none());

        // Click '+' New Tab button -> creates blank launcher tab.
        win.click("tabbar-new-tab", cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).tabs.len(), 2);
        assert!(state.read(cx).active_tab().is_blank_launcher());
    })
    .unwrap();
}

#[gpui_kit::test]
fn add_account_cancel_preserves_drafts_reopen_pending_hydrates_and_screen_leave_clears_summary(
    cx: &mut TestAppContext,
) {
    let repo_a = sample_project(901, "alpha", "acme");
    let repo_b = sample_project(902, "beta", "acme");
    let hosts = sample_hosts();
    let host1_key = host_session_key(&hosts[0]);
    let (window, shell) = mount_tabs_shell(cx, hosts, vec![repo_a.clone(), repo_b.clone()], Prefs::default());

    // 1. AddAccount -> cancel_add_account must preserve TabViewPool and unsent MR draft (HIGH #1).
    let tab_a = cx
        .update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();
            state.update(cx, |s, cx| {
                s.select_project_on_screen(repo_a.clone(), Screen::MergeRequests, cx);
                let tid = s.active_tab_id;
                s.set_project_permissions_for_tab(tid, ProjectPermissions::with_level(ACCESS_MAINTAINER, false), cx);
            });
            let tab_a = state.read(cx).active_tab_id;
            let mr = sample_mr(99, "feat: preserve draft", false);
            let mrs = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
            mrs.update(cx, |v, cx| {
                v.set_fixture_data(
                    vec![mr.clone()], MrListCounts::default(), Some(mr), vec![], vec![],
                    vec![], vec![], vec![],
                    Some(MrApprovals { user_can_approve: true, ..MrApprovals::default() }),
                    vec![], vec![], cx,
                );
                v.set_fixture_comment_draft("Important unsent MR draft", win, cx);
            });
            win.render_frame(cx);
            assert!(state.read(cx).active_tab().summary.can_merge_mr);
            assert_eq!(shell.read(cx).tab_view_pool_len(), 1);

            state.update(cx, |s, cx| s.open_add_account(cx));
            win.render_frame(cx);
            assert!(!state.read(cx).is_authenticated());
            assert_eq!(shell.read(cx).tab_view_pool_len(), 1, "AddAccount must not wipe TabViewPool");

            state.update(cx, |s, cx| s.cancel_add_account(cx));
            win.render_frame(cx);
            assert!(state.read(cx).is_authenticated());
            let mrs_after = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
            assert!(mrs_after.read(cx).has_unsent_draft(cx), "unsent draft must survive AddAccount cancel");

            // 2. Same-tab screen switch closes open confirm dialogs and clears MR summary (MEDIUM #4 & #5).
            win.click("mr-widget-merge-btn", cx);
            assert!(win.has_active_dialog(cx));
            state.update(cx, |s, cx| s.set_screen(Screen::Issues, cx));
            tab_a
        })
        .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert!(!win.has_active_dialog(cx), "same-tab screen switch must close open confirm dialogs");
        assert!(!state.read(cx).tab(tab_a).unwrap().summary.can_merge_mr, "leaving MergeRequests must clear MR summary");

        // 3. Reopening a closed pending_restore tab triggers hydration immediately when projects are cached (HIGH #3).
        state.update(cx, |s, cx| {
            s.select_project(repo_b.clone(), cx);
            s.select_host("code.internal.test", cx);
            s.select_host("gitlab.example.com", cx);
        });
        assert_eq!(state.read(cx).tabs.len(), 2);
        let pending_id = state.read(cx).tabs[1].id;
        assert!(state.read(cx).tab(pending_id).unwrap().pending_restore.is_some());
        state.update(cx, |s, cx| {
            s.close_tab(pending_id, cx);
            s.projects = vec![repo_a.clone(), repo_b.clone()];
            s.reopen_closed_tab(cx);
        });
        assert!(
            state.read(cx).active_tab().pending_restore.is_none()
                && state.read(cx).active_tab().project_id() == Some(902),
            "reopened pending_restore tab must hydrate instead of staying stuck"
        );

        // 4. Unowned host (owner_user == None) never overwrites an existing owned host_tabs entry (HIGH #2).
        assert_eq!(
            state.read(cx).prefs.host_tabs.get(&host1_key).and_then(|e| e.owner_user.as_deref()),
            Some("alice")
        );
        state.update(cx, |s, cx| {
            s.current_user = None;
            if let Some(h) = s.active_host.as_mut() { h.user = None; }
            s.open_new_tab(cx);
            s.set_screen(Screen::Todos, cx);
        });
        assert_eq!(
            state.read(cx).prefs.host_tabs.get(&host1_key).and_then(|e| e.owner_user.as_deref()),
            Some("alice"),
            "unowned session must never clobber owned saved host_tabs"
        );
    })
    .unwrap();
}
