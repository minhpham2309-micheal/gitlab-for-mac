use std::sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex};

use gpui_kit::{
    component::input::InputState, div, point, px, size, test::TestWindowExt as _, AppContext as _,
    Bounds, Context, ElementId, Entity, IntoElement, Keystroke, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, WindowBounds, WindowOptions,
};

use gitlab_for_mac::config::HostAuth;
use gitlab_for_mac::gitlab::{
    ActivityFilterTab, EventPushData, Group, LabelSortField, LabelTab, MemberOrigin, Project,
    ProjectEvent, ProjectLabel, ProjectMember, ProjectPermissions, SharedGroup, SortDir, User,
    ACCESS_DEVELOPER, ACCESS_MAINTAINER, ACCESS_OWNER,
};
use gitlab_for_mac::gpui_app::{
    init_app,
    pajamas::{
        patterns::{
            evaluate_guarded_confirm, ConfirmContextGuard, ConfirmOutcome, DestructiveConfirmSpec,
            DestructiveConfirmTier,
        },
        search::{
            FilterOperator, FilterTokenSpec, GlFilteredSearch, GlFilteredSearchState,
            GlSearchBoxByClick,
        },
    },
    screens::manage::{
        labels_model::filter_and_sort_labels,
        members_invite_modal::filter_shareable_groups,
        members_model::{can_edit_direct_member, status_emoji_display},
    },
    shell::AppShell,
    state::{AppEvent, AppState, LabelFormBreadcrumb, TabId},
};
use gitlab_for_mac::nav::{NavSection, Screen, SidebarSection};
use gitlab_for_mac::prefs::Prefs;

fn cid(parent: impl Into<ElementId>, child: &'static str) -> ElementId {
    ElementId::NamedChild(parent.into().into(), child.into())
}

fn sample_project(id: u64, name: &str, path: &str) -> Project {
    Project {
        id, name: name.into(), path_with_namespace: path.into(), default_branch: Some("main".into()),
        web_url: format!("https://gitlab.example.com/{path}"), last_activity_at: None, star_count: 1, avatar_url: None,
    }
}

fn mount_manage_shell(cx: &mut TestAppContext) -> (gpui_kit::AnyWindowHandle, Entity<AppShell>) {
    cx.update(init_app);
    cx.update(|cx| {
        let host = HostAuth {
            hostname: "gitlab.example.com".into(), api_host: "gitlab.example.com".into(),
            api_protocol: "https".into(), token: "aaaaaaaaaaaa".into(), user: Some("alice".into()),
        };
        let projects = vec![
            sample_project(10, "demo-service", "acme/backend/demo-service"),
            sample_project(20, "web-portal", "acme/frontend/web-portal"),
        ];
        let state = cx.new(|_| AppState::from_parts(vec![host.clone()], Some(host), projects, Prefs::default(), "Ready"));
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1280.), px(800.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        ).expect("open manage shell")
    })
}

fn set_tab_perms(state: &Entity<AppState>, tab_id: TabId, perms: ProjectPermissions, cx: &mut gpui_kit::App) {
    state.update(cx, |s, cx| {
        if let Some(tab) = s.tab_mut(tab_id) { tab.project_permissions = perms; }
        cx.emit(AppEvent::TabPermissionsChanged { tab_id });
        cx.notify();
    });
}

#[gpui_kit::test]
fn native_manage_sidebar_and_multi_tab_isolation(cx: &mut TestAppContext) {
    assert_eq!(SidebarSection::Manage.native(), Some(NavSection::Manage));
    assert_eq!(SidebarSection::Manage.web_subpath("main"), None);
    assert_eq!(NavSection::Manage.screens(), &[Screen::Activity, Screen::Members, Screen::Labels]);

    let (window, shell) = mount_manage_shell(cx);
    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let (p1, p2) = { let st = state.read(cx); (st.projects[0].clone(), st.projects[1].clone()) };
        state.update(cx, |s, cx| { s.select_project(p1, cx); s.set_screen(Screen::Members, cx); });
        let tab_a = state.read(cx).active_tab_id;
        set_tab_perms(&state, tab_a, ProjectPermissions::with_levels(ACCESS_MAINTAINER, ACCESS_MAINTAINER, false), cx);
        win.render_frame(cx);
        let mem_a = shell.update(cx, |sh, cx| sh.ensure_members_view(win, cx));
        let mem_fs = mem_a.read(cx).filter_state().clone();
        mem_fs.update(cx, |fs, cx| { fs.parse_query("role=maintainer").unwrap(); cx.notify(); });

        // Open Tab B on Labels with an unsent draft; verify Tab A and Tab B stay completely isolated.
        let tab_b = state.update(cx, |s, cx| {
            let tid = s.open_new_tab(cx);
            s.select_project(p2, cx);
            s.set_screen(Screen::Labels, cx);
            tid
        });
        set_tab_perms(&state, tab_b, ProjectPermissions::with_levels(ACCESS_MAINTAINER, ACCESS_MAINTAINER, false), cx);
        win.render_frame(cx);
        let lbl_b = shell.update(cx, |sh, cx| sh.ensure_labels_view(win, cx));
        lbl_b.update(cx, |v, cx| { v.open_new_label_form(win, cx); v.set_fixture_form_title("triage", win, cx); });
        win.render_frame(cx);

        assert!(lbl_b.read(cx).has_unsent_draft(cx));
        assert_eq!(mem_a.read(cx).filter_state().read(cx).serialize_query(), "role=maintainer");
        assert_ne!(tab_a, tab_b);
        state.update(cx, |s, cx| s.activate_tab(tab_a, cx));
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::Members);
        assert_eq!(mem_a.read(cx).filter_state().read(cx).serialize_query(), "role=maintainer");
    }).unwrap();
}

#[gpui_kit::test]
fn members_view_filtering_role_gating_and_permissions_change(cx: &mut TestAppContext) {
    let (window, shell) = mount_manage_shell(cx);
    let mv = cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let p1 = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| { s.select_project(p1, cx); s.set_screen(Screen::Members, cx); });
        let tab_id = state.read(cx).active_tab_id;
        set_tab_perms(&state, tab_id, ProjectPermissions::with_levels(ACCESS_DEVELOPER, ACCESS_DEVELOPER, false), cx);
        win.render_frame(cx);
        let mv = shell.update(cx, |sh, cx| sh.ensure_members_view(win, cx));

        let members = vec![
            ProjectMember { id: 1, username: "alice".into(), name: "Alice".into(), state: "active".into(), effective_access_level: ACCESS_OWNER, direct_access_level: Some(ACCESS_OWNER), is_direct: true, origin: MemberOrigin::Direct, ..Default::default() },
            ProjectMember { id: 2, username: "bob".into(), name: "Bob".into(), state: "active".into(), effective_access_level: ACCESS_MAINTAINER, direct_access_level: Some(ACCESS_MAINTAINER), is_direct: true, origin: MemberOrigin::Direct, ..Default::default() },
            ProjectMember { id: 3, username: "carol".into(), name: "Carol".into(), state: "blocked".into(), effective_access_level: ACCESS_DEVELOPER, is_direct: false, origin: MemberOrigin::Inherited { group_name: "backend".into(), group_full_path: "acme/backend".into() }, ..Default::default() },
        ];
        let shared = vec![SharedGroup { group_id: 9, group_name: "QA".into(), group_full_path: "acme/qa".into(), group_access_level: 30, expires_at: None }];
        mv.update(cx, |v, cx| v.set_fixture_data(members.clone(), shared.clone(), vec![], cx));
        win.render_frame(cx);
        assert!(win.try_find("mem-invite-member").is_none());

        let mv_fs = mv.read(cx).filter_state().clone();
        for (q, expected_ids) in [("membership=direct", vec![1, 2]), ("role=maintainer", vec![2]), ("state=blocked", vec![3]), ("carol", vec![3])] {
            mv_fs.update(cx, |fs, cx| { fs.parse_query(q).unwrap(); cx.notify(); });
            let got: Vec<u64> = mv.read(cx).filtered_members(cx).into_iter().map(|m| m.id).collect();
            assert_eq!(got, expected_ids, "query {q}");
        }
        mv_fs.update(cx, |fs, cx| { fs.clear(); cx.notify(); });

        assert!(!can_edit_direct_member(&members[0], &members, true, ACCESS_OWNER, Some(99)));
        assert!(!can_edit_direct_member(&members[1], &members, true, ACCESS_MAINTAINER, Some(2)));
        assert!(can_edit_direct_member(&members[1], &members, true, ACCESS_OWNER, Some(99)));
        let groups: Vec<Group> = serde_json::from_str(
            r#"[{"id":8,"name":"backend","full_path":"acme/backend"},{"id":9,"name":"qa","full_path":"acme/qa"},{"id":10,"name":"sec","full_path":"acme/sec"}]"#,
        ).unwrap();
        let avail = filter_shareable_groups(groups, "acme/backend/demo-service", &shared);
        assert_eq!(avail.iter().map(|g| g.id).collect::<Vec<_>>(), vec![10]);

        // Live typing in filter_input updates filtered_members immediately (no 1-frame lag).
        let mv_in = mv.read(cx).filter_input().clone();
        mv_in.update(cx, |i, cx| i.set_value("bob", win, cx));
        win.render_frame(cx);
        assert_eq!(mv.read(cx).filtered_members(cx).iter().map(|m| m.id).collect::<Vec<_>>(), vec![2]);
        mv_in.update(cx, |i, cx| i.set_value("", win, cx));
        win.render_frame(cx);
        assert_eq!(mv.read(cx).filtered_members(cx).len(), 3);

        // Maintainer opens role & expiration editors once current_user is known; opening expiration never starts saving.
        set_tab_perms(&state, tab_id, ProjectPermissions::with_levels(ACCESS_OWNER, ACCESS_OWNER, false), cx);
        win.render_frame(cx);
        assert!(win.find("mem-invite-member").visible());
        mv.update(cx, |v, cx| v.open_role_editor(&members[1], cx));
        assert!(!mv.read(cx).has_active_editor());
        state.update(cx, |s, cx| {
            s.current_user = Some(User { id: 99, username: "lead".into(), name: "Lead".into(), avatar_url: None });
            cx.notify();
        });
        let mut bob_with_exp = members[1].clone();
        bob_with_exp.expires_at = Some("2027-06-01".into());
        mv.update(cx, |v, cx| v.open_expiration_editor(&bob_with_exp, win, cx));
        win.render_frame(cx);
        assert!(mv.read(cx).has_active_editor() && !mv.read(cx).is_editor_saving());
        mv.update(cx, |v, cx| v.open_role_editor(&members[1], cx));
        assert!(mv.read(cx).has_active_editor());
        set_tab_perms(&state, tab_id, ProjectPermissions::with_levels(ACCESS_DEVELOPER, ACCESS_DEVELOPER, false), cx);
        mv
    }).unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, win, cx| {
        win.render_frame(cx);
        assert!(!mv.read(cx).has_active_editor());
    }).unwrap();
}

#[gpui_kit::test]
fn labels_view_tabs_prioritized_draft_group_restriction_and_breadcrumb(cx: &mut TestAppContext) {
    let (window, shell) = mount_manage_shell(cx);
    let (state, lv) = cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let p1 = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| { s.select_project(p1, cx); s.set_screen(Screen::Labels, cx); });
        let tab_id = state.read(cx).active_tab_id;
        set_tab_perms(&state, tab_id, ProjectPermissions::with_levels(ACCESS_MAINTAINER, ACCESS_MAINTAINER, false), cx);
        win.render_frame(cx);
        let lv = shell.update(cx, |sh, cx| sh.ensure_labels_view(win, cx));

        let proj_prio = ProjectLabel { id: 1, name: "critical".into(), color: "#d9534f".into(), priority: Some(1), is_project_label: true, subscribed: true, ..Default::default() };
        let group_lbl = ProjectLabel { id: 2, name: "team::core".into(), color: "#1f75cb".into(), is_project_label: false, ..Default::default() };
        let archived_lbl = ProjectLabel { id: 3, name: "legacy".into(), color: "#6699cc".into(), is_project_label: true, archived: true, ..Default::default() };
        let labels = vec![proj_prio.clone(), group_lbl.clone(), archived_lbl];
        let (prio, other) = filter_and_sort_labels(&labels, LabelTab::Active, "", LabelSortField::Name, SortDir::Asc);
        assert_eq!((prio.len(), other.len()), (1, 1));
        assert_eq!(filter_and_sort_labels(&labels, LabelTab::Archived, "", LabelSortField::Name, SortDir::Asc).1.len(), 1);
        assert_eq!(filter_and_sort_labels(&labels, LabelTab::Subscribed, "", LabelSortField::Name, SortDir::Asc).0.len(), 1);

        lv.update(cx, |v, cx| { v.set_fixture_labels(labels, cx); v.open_edit_label_form(&group_lbl, win, cx); });
        assert!(!lv.read(cx).is_form_open());

        lv.update(cx, |v, cx| v.open_edit_label_form(&proj_prio, win, cx));
        assert!(lv.read(cx).is_form_open() && !lv.read(cx).has_unsent_draft(cx));
        assert_eq!(state.read(cx).active_tab().summary.label_form_mode, Some(LabelFormBreadcrumb::Edit("critical".into())));
        lv.update(cx, |v, cx| v.set_fixture_form_title("critical-p0", win, cx));
        assert!(lv.read(cx).has_unsent_draft(cx));
        lv.update(cx, |v, cx| v.set_fixture_form_title("critical", win, cx));
        assert!(!lv.read(cx).has_unsent_draft(cx));
        // Navigating away clears label_form_mode and returning restores it while the form stays open.
        state.update(cx, |s, cx| s.set_screen(Screen::Activity, cx));
        (state, lv)
    }).unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, win, cx| {
        assert_eq!(state.read(cx).active_tab().summary.label_form_mode, None);
        state.update(cx, |s, cx| s.set_screen(Screen::Labels, cx));
        win.render_frame(cx);
    }).unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, _, cx| {
        assert_eq!(state.read(cx).active_tab().summary.label_form_mode, Some(LabelFormBreadcrumb::Edit("critical".into())));
        lv.update(cx, |v, cx| v.close_label_form(cx));
        assert_eq!(state.read(cx).active_tab().summary.label_form_mode, None);
    }).unwrap();
}

struct SearchWidgetsHarness {
    fs_state: Entity<GlFilteredSearchState>,
    fs_input: Entity<InputState>,
    sb_input: Entity<InputState>,
    fs_submits: Arc<AtomicUsize>,
    sb_queries: Arc<Mutex<Vec<String>>>,
}

impl Render for SearchWidgetsHarness {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (fs_n, sb_q) = (self.fs_submits.clone(), self.sb_queries.clone());
        div().size_full().flex().flex_col().gap_3().p_4()
            .child(GlFilteredSearch::new("m-fs", self.fs_state.clone(), self.fs_input.clone())
                .on_submit(move |_, _, _| { fs_n.fetch_add(1, Ordering::SeqCst); }).render(cx))
            .child(GlSearchBoxByClick::new("m-sb", self.sb_input.clone())
                .on_submit(move |q, _, _| sb_q.lock().unwrap().push(q.to_string())).render(window, cx))
    }
}

#[gpui_kit::test]
fn confirm_context_guard_and_search_submit_callbacks(cx: &mut TestAppContext) {
    let (window, shell) = mount_manage_shell(cx);
    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let (p1, p2) = { let st = state.read(cx); (st.projects[0].clone(), st.projects[1].clone()) };
        state.update(cx, |s, cx| { s.select_project(p1, cx); s.set_screen(Screen::Labels, cx); });
        let (h_ep, tab_id, p_ep) = { let st = state.read(cx); (st.host_epoch, st.active_tab_id, st.active_tab().project_epoch) };
        let guard: ConfirmContextGuard = std::rc::Rc::new({
            let st = state.clone();
            move |app| st.read(app).is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::Labels)
        });
        let promote = DestructiveConfirmSpec {
            title: "Promote".into(), action_label: "Promote".into(), host: "gitlab.example.com".into(),
            project: "acme/backend/demo-service".into(), target: "bug".into(), detail: None,
            tier: DestructiveConfirmTier::TypedName { expected: "bug".into() },
        };
        assert_eq!(evaluate_guarded_confirm(&promote, "wrong", &|| guard(cx)), ConfirmOutcome::RejectedMismatch);
        assert_eq!(evaluate_guarded_confirm(&promote, "bug", &|| guard(cx)), ConfirmOutcome::Confirmed);
        state.update(cx, |s, cx| s.select_project(p2, cx));
        assert_eq!(evaluate_guarded_confirm(&promote, "bug", &|| guard(cx)), ConfirmOutcome::AbortedStaleContext);
        win.render_frame(cx);
    }).unwrap();

    // Verify GlFilteredSearch "go", token ×, clear-all & GlSearchBoxByClick clear/Esc submit callbacks.
    let fs_submits = Arc::new(AtomicUsize::new(0));
    let sb_queries = Arc::new(Mutex::new(Vec::new()));
    let (fs_n, sb_q) = (fs_submits.clone(), sb_queries.clone());
    let (win2, harness) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(900.), px(400.)));
        gpui_kit::open_window(WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() }, cx, move |w, cx| {
            let fs_state = cx.new(|_| GlFilteredSearchState::new(vec![
                FilterTokenSpec::new("role", "Role", &[FilterOperator::Is]),
                FilterTokenSpec::new("state", "State", &[FilterOperator::Is]),
            ]));
            let fs_input = cx.new(|cx| InputState::new(w, cx));
            let sb_input = cx.new(|cx| InputState::new(w, cx));
            cx.new(|_| SearchWidgetsHarness { fs_state, fs_input, sb_input, fs_submits: fs_n, sb_queries: sb_q })
        }).unwrap()
    });
    cx.update_window(win2, |_, win, cx| {
        let (fs_in, fs_st, sb_in) = { let h = harness.read(cx); (h.fs_input.clone(), h.fs_state.clone(), h.sb_input.clone()) };
        fs_in.update(cx, |i, cx| i.set_value("role=owner state=active", win, cx));
        win.render_frame(cx);
        win.click(cid("m-fs", "go"), cx);
        assert_eq!(fs_st.read(cx).tokens.len(), 2);
        assert_eq!(fs_submits.load(Ordering::SeqCst), 1);
        win.render_frame(cx);
        win.click(cid(cid("m-fs", "tok-0"), "rm"), cx);
        assert_eq!(fs_st.read(cx).tokens.len(), 1);
        assert_eq!(fs_submits.load(Ordering::SeqCst), 2);
        win.render_frame(cx);
        win.click(cid("m-fs", "clr-all"), cx);
        assert!(fs_st.read(cx).tokens.is_empty());
        assert_eq!(fs_submits.load(Ordering::SeqCst), 3);

        sb_in.update(cx, |i, cx| i.set_value("bug", win, cx));
        win.render_frame(cx);
        win.click(cid("m-sb", "clr"), cx);
        assert_eq!(sb_queries.lock().unwrap().as_slice(), &[""]);

        sb_in.update(cx, |i, cx| { i.set_value("docs", win, cx); i.focus(win, cx); });
        win.render_frame(cx);
    }).unwrap();
    cx.dispatch_keystroke(win2, Keystroke::parse("escape").unwrap());
    cx.run_until_parked();
    assert_eq!(sb_queries.lock().unwrap().as_slice(), &["", ""]);
}

#[gpui_kit::test]
fn activity_and_members_ui_parity_controls_and_status_emoji(cx: &mut TestAppContext) {
    assert_eq!(status_emoji_display(Some("palm_tree")).as_deref(), Some("🌴"));
    assert_eq!(status_emoji_display(Some(":rocket:")).as_deref(), Some("🚀"));
    assert_eq!(status_emoji_display(Some("🎉")).as_deref(), Some("🎉"));
    assert_eq!(status_emoji_display(Some("unknown_custom_code")), None);

    let (window, shell) = mount_manage_shell(cx);
    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let p1 = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| {
            s.current_user = Some(User { id: 99, username: "lead".into(), name: "Lead".into(), avatar_url: None });
            s.select_project(p1, cx);
            s.set_screen(Screen::Activity, cx);
        });
        let tab_id = state.read(cx).active_tab_id;
        set_tab_perms(&state, tab_id, ProjectPermissions::with_levels(ACCESS_OWNER, ACCESS_OWNER, false), cx);
        win.render_frame(cx);

        let av = shell.update(cx, |sh, cx| sh.ensure_activity_view(win, cx));
        let events = vec![
            ProjectEvent {
                id: 101, action_name: "accepted".into(), target_type: Some("MergeRequest".into()),
                target_iid: Some(43), target_title: Some("Add native Manage section".into()),
                created_at: Some("2026-12-07T09:00:00Z".into()),
                ..Default::default()
            },
            ProjectEvent {
                id: 102, action_name: "pushed to".into(),
                push_data: Some(EventPushData {
                    action: Some("pushed".into()), ref_type: Some("branch".into()),
                    git_ref: Some("main".into()), commit_count: 2,
                    commit_from: Some("deadbeef".into()), commit_to: Some("cafebabe".into()),
                    commit_title: Some("feat: align UI".into()),
                }),
                ..Default::default()
            },
        ];
        av.update(cx, |v, cx| v.set_fixture_events(ActivityFilterTab::All, events, cx));
        win.render_frame(cx);
        assert!(win.find("act-row-0-101").visible());
        assert!(win.find("act-row-1-102").visible());
        assert!(win.try_find(cid("act-tabs", "scroll-left")).is_none());

        state.update(cx, |s, cx| s.set_screen(Screen::Members, cx));
        win.render_frame(cx);
        let mv = shell.update(cx, |sh, cx| sh.ensure_members_view(win, cx));
        let members = vec![
            ProjectMember {
                id: 2, username: "bob".into(), name: "Bob Engineer".into(), state: "active".into(),
                effective_access_level: ACCESS_MAINTAINER, direct_access_level: Some(ACCESS_MAINTAINER),
                is_direct: true, origin: MemberOrigin::Direct, status_emoji: Some("palm_tree".into()),
                access_granted_at: Some("2026-01-10T00:00:00Z".into()), ..Default::default()
            },
        ];
        mv.update(cx, |v, cx| v.set_fixture_data(members, vec![], vec![], cx));
        win.render_frame(cx);
        assert!(win.find("mem-row-2").visible());
        assert!(win.find("mem-role-btn-2").visible());
        assert!(win.find("mem-exp-btn-2").visible());
        assert!(win.find("mem-invite-member").visible());
    }).unwrap();
}
