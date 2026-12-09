use gpui_kit::{
    component::{diff::DiffMode, ActiveTheme as _, WindowExt as _},
    point, px, size,
    test::TestWindowExt as _,
    AppContext as _, Bounds, Focusable as _, Modifiers, MouseButton, MouseDownEvent,
    NavigationDirection, PlatformInput, TestAppContext, WindowBounds, WindowOptions,
};

use gitlab_for_mac::config::HostAuth;
use gitlab_for_mac::gitlab::Project;
use gitlab_for_mac::gpui_app::{
    actions::{
        GoPreferences, MergeMrAction, NavBack, NavForward, TogglePalette, ToggleRightPanel, ZoomIn,
        ZoomReset,
    },
    fonts::{GITLAB_MONO_FONT, GITLAB_SANS_FONT, JETBRAINS_MONO_FONT, SYSTEM_UI_FONT},
    init_app,
    nav_history::NavTarget,
    pajamas::tokens::PajamasTokens,
    pajamas_theme::{status_icon_path, studio_panel_border, STUDIO_PANEL_RADIUS},
    shell::AppShell,
    state::AppState,
    studio_bloom::{
        BLOOM_BOTTOM_HEIGHT, BLOOM_BOTTOM_RIGHT_OFFSET, BLOOM_BOTTOM_WIDTH, BLOOM_SIDE_HEIGHT,
        BLOOM_SIDE_WIDTH,
    },
    studio_right_panel::STUDIO_RIGHT_PANEL_WIDTH,
    studio_right_rail::STUDIO_RIGHT_RAIL_WIDTH,
};
use gitlab_for_mac::nav::Screen;
use gitlab_for_mac::prefs::{Prefs, SpinnerStyle, DEFAULT_UI_FONT_SIZE};

fn sample_hosts() -> Vec<HostAuth> {
    vec![
        HostAuth {
            hostname: "gitlab.example.com".into(),
            api_host: "gitlab.example.com".into(),
            api_protocol: "https".into(),
            token: "glpat-fixture-1".into(),
            user: Some("alice".into()),
        },
        HostAuth {
            hostname: "code.internal.test".into(),
            api_host: "code.internal.test".into(),
            api_protocol: "https".into(),
            token: "glpat-fixture-2".into(),
            user: Some("bob".into()),
        },
    ]
}

fn sample_projects() -> Vec<Project> {
    vec![Project {
        id: 101,
        name: "demo-app".into(),
        path_with_namespace: "team/demo-app".into(),
        default_branch: Some("main".into()),
        web_url: "https://gitlab.example.com/team/demo-app".into(),
        last_activity_at: Some("2026-11-26T00:00:00Z".into()),
        star_count: 7,
        avatar_url: None,
    }]
}

fn mount_shell_with_prefs(
    cx: &mut TestAppContext,
    prefs: Prefs,
) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<AppShell>) {
    cx.update(init_app);
    cx.update(|cx| {
        let hosts = sample_hosts();
        let active = hosts.first().cloned();
        let state = cx.new(|_| {
            AppState::from_parts(hosts, active, sample_projects(), prefs, "Ready")
        });
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1280.), px(800.)));
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                let state = state.clone();
                cx.new(|cx| AppShell::new(state, window, cx))
            },
        )
        .expect("open headless shell")
    })
}

fn mount_shell(cx: &mut TestAppContext) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<AppShell>) {
    mount_shell_with_prefs(cx, Prefs::default())
}

#[gpui_kit::test]
fn shell_mounts_routes_screens_and_toggles_sidebar_collapse(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, win, cx| {
        win.draw(cx).clear(cx);
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().screen, Screen::Projects);
        assert!(!state.read(cx).sidebar_collapsed);

        state.update(cx, |s, cx| s.toggle_sidebar(cx));
        assert!(state.read(cx).sidebar_collapsed);

        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project(proj, cx));
        assert_eq!(state.read(cx).active_tab().screen, Screen::ProjectOverview);

        state.update(cx, |s, cx| s.set_screen(Screen::Repository, cx));
        assert_eq!(state.read(cx).active_tab().screen, Screen::Repository);

        state.update(cx, |s, cx| s.set_screen(Screen::MergeRequests, cx));
        assert_eq!(state.read(cx).active_tab().screen, Screen::MergeRequests);
        win.draw(cx).clear(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn host_switch_bumps_epochs_and_resets_project_state(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project(proj, cx));
        let h_before = state.read(cx).host_epoch;
        let tab_before = state.read(cx).active_tab_id;
        assert!(state.read(cx).active_tab().project.is_some());

        state.update(cx, |s, cx| s.select_host("code.internal.test", cx));
        assert!(state.read(cx).host_epoch > h_before);
        assert_ne!(state.read(cx).active_tab_id, tab_before);
        assert!(state.read(cx).active_tab().project.is_none());
        assert_eq!(state.read(cx).active_tab().screen, Screen::Projects);
        win.draw(cx).clear(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn palette_toggle_confirm_dialog_and_diff_mode_toggle_work(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, win, cx| {
        win.draw(cx).clear(cx);
        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.draw(cx).clear(cx);
        assert!(!shell.read(cx).is_palette_open());
        win.dispatch_action(Box::new(TogglePalette), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        assert!(shell.read(cx).is_palette_open());
        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.draw(cx).clear(cx);
        // Without an open MR active, destructive MergeMrAction must be rejected.
        win.dispatch_action(Box::new(MergeMrAction), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        assert!(!win.has_active_dialog(cx));
        let state = shell.read(cx).state().clone();
        // Even with an open MR active, lacking merge permission must still block MergeMrAction.
        state.update(cx, |s, _| {
            let sum = &mut s.active_tab_mut().summary;
            sum.can_review_mr = true;
            sum.can_merge_mr = false;
            sum.active_mr_iid = Some(42);
            sum.active_mr_label = Some("!42 Fix race".into());
        });
        win.dispatch_action(Box::new(MergeMrAction), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        assert!(!win.has_active_dialog(cx));
        let state = shell.read(cx).state().clone();
        state.update(cx, |s, _| {
            s.active_tab_mut().summary.can_merge_mr = true;
        });
        win.dispatch_action(Box::new(MergeMrAction), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        assert!(win.has_active_dialog(cx));
        win.close_all_dialogs(cx);

        let mrs = shell.update(cx, |s, cx| s.ensure_mrs_view(win, cx));
        assert_eq!(mrs.read(cx).diff_mode(cx), DiffMode::Unified);
        mrs.update(cx, |v, cx| v.toggle_diff_mode(cx));
        assert_eq!(mrs.read(cx).diff_mode(cx), DiffMode::Split);

        // Preferences navigation and live UI font scaling shortcuts.
        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.dispatch_action(Box::new(GoPreferences), cx);
        win.dispatch_action(Box::new(ZoomIn), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().screen, Screen::Preferences);
        assert_eq!(state.read(cx).prefs.ui_font_size(), DEFAULT_UI_FONT_SIZE + 1);
        win.draw(cx).clear(cx);
        win.dispatch_action(Box::new(ZoomReset), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, _, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).prefs.ui_font_size(), DEFAULT_UI_FONT_SIZE);
    })
    .unwrap();
}

#[gpui_kit::test]
fn back_and_forward_navigation_tracks_screens_dirs_files_and_clears_on_host_switch(
    cx: &mut TestAppContext,
) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, win, cx| {
        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.draw(cx).clear(cx);
        let state = shell.read(cx).state().clone();
        assert!(!state.read(cx).can_go_back());
        assert!(!state.read(cx).can_go_forward());

        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project(proj, cx));
        state.update(cx, |s, cx| s.record_overview_dir("main".into(), "src".into(), cx));
        state.update(cx, |s, cx| s.set_screen(Screen::MergeRequests, cx));
        state.update(cx, |s, cx| {
            s.open_repo_file(101, Some("main".into()), "src/main.rs".into(), None, None, cx)
        });
        assert_eq!(state.read(cx).active_tab().screen, Screen::Repository);
        assert!(state.read(cx).can_go_back());
        assert!(!state.read(cx).can_go_forward());

        win.dispatch_action(Box::new(NavBack), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().screen, Screen::MergeRequests);
        assert!(state.read(cx).can_go_forward());
        win.dispatch_action(Box::new(NavBack), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().screen, Screen::ProjectOverview);
        assert_eq!(
            state.read(cx).active_tab().history.current().target,
            NavTarget::OverviewDir { git_ref: "main".into(), path: "src".into() }
        );
        win.dispatch_action(Box::new(NavBack), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().screen, Screen::ProjectOverview);
        assert_eq!(
            state.read(cx).active_tab().history.current().target,
            NavTarget::OverviewDir { git_ref: "main".into(), path: String::new() }
        );
        // Opening a project from a blank launcher resets history so Back stops at ProjectOverview.
        assert!(!state.read(cx).can_go_back());
        win.dispatch_action(Box::new(NavForward), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        assert_eq!(state.read(cx).active_tab().screen, Screen::ProjectOverview);
        assert_eq!(
            state.read(cx).active_tab().history.current().target,
            NavTarget::OverviewDir { git_ref: "main".into(), path: "src".into() }
        );
        assert!(state.read(cx).can_go_back());
        assert!(state.read(cx).can_go_forward());

        state.update(cx, |s, cx| s.select_host("code.internal.test", cx));
        assert!(!state.read(cx).can_go_back());
        assert!(!state.read(cx).can_go_forward());
        win.draw(cx).clear(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn sidebar_project_block_has_individual_targets_and_collapsed_layout_is_aligned(
    cx: &mut TestAppContext,
) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project(proj, cx));
        win.render_frame(cx);

        let card = win.find("sidebar-project-card");
        let pinned_toggle = win.find("sidebar-pinned-toggle");
        let pinned_issues = win.find("pinned-issues");
        let pinned_mrs = win.find("pinned-merge_requests");
        assert!(card.visible());
        assert!(pinned_toggle.visible());
        assert!(pinned_issues.visible());
        assert!(pinned_mrs.visible());
        assert!(card.bounds().bottom() <= pinned_toggle.bounds().top());
        assert!(pinned_toggle.bounds().bottom() <= pinned_issues.bounds().top());
        assert!(pinned_issues.bounds().bottom() <= pinned_mrs.bounds().top());

        win.click("pinned-issues", cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::Issues);
        win.click("sidebar-project-card", cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::ProjectOverview);
        win.click("sidebar-pinned-toggle", cx);
        win.render_frame(cx);
        assert!(win.try_find("pinned-issues").is_none());

        win.click("sidebar-collapse-button", cx);
        assert!(state.read(cx).sidebar_collapsed);
    })
    .unwrap();

    let collapsed_prefs = Prefs { sidebar_collapsed: true, ..Prefs::default() };
    let (cwin, cshell) = mount_shell_with_prefs(cx, collapsed_prefs);
    cx.update_window(cwin, |_, win, cx| {
        let state = cshell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project(proj, cx));
        win.render_frame(cx);

        let card = win.find("sidebar-project-card").bounds();
        let avatar = win.find("sidebar-project-avatar").bounds();
        let first_nav = win.find("0-0-0").bounds();
        let last_proj_nav = win.find("0-0-8").bounds();
        let first_tools_nav = win.find("1-0-0").bounds();
        let theme_btn = win.find("toggle-theme").bounds();
        let expand_btn = win.find("collapse").bounds();

        let axis = first_nav.center().x;
        for (name, b) in [
            ("project-card", card),
            ("project-avatar", avatar),
            ("first-tools-nav", first_tools_nav),
            ("toggle-theme", theme_btn),
            ("expand-btn", expand_btn),
        ] {
            assert!(
                b.left() >= px(0.) && b.right() <= px(48.),
                "{name} overflows collapsed 48px sidebar: {b:?}"
            );
            let dx = (b.center().x - axis).abs();
            assert!(
                dx <= px(1.0),
                "{name} center {:?} misaligned from nav icon axis {axis:?} (bounds: {b:?})",
                b.center().x
            );
        }
        assert!(
            expand_btn.top() >= theme_btn.bottom(),
            "collapsed footer buttons should stack vertically: theme={theme_btn:?}, expand={expand_btn:?}"
        );
        assert!(
            first_tools_nav.top() - last_proj_nav.bottom() >= px(8.),
            "collapsed Tools group should be separated from project nav: last={last_proj_nav:?}, tools={first_tools_nav:?}"
        );

        win.click("collapse", cx);
        assert!(!state.read(cx).sidebar_collapsed);
    })
    .unwrap();
}

#[gpui_kit::test]
fn studio_floating_panel_and_unified_breadcrumb_render_across_screens(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, win, cx| {
        win.render_frame(cx);
        assert!(win.find("studio-main-panel").visible());
        assert!(win.find("studio-panel-breadcrumb").visible());
        assert!(win.find("topbar-global-search").visible());

        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| s.select_project(proj, cx));
        win.render_frame(cx);
        assert!(win.find("studio-panel-breadcrumb").visible());

        for screen in [
            Screen::Activity,
            Screen::Members,
            Screen::Labels,
            Screen::Pipelines,
            Screen::Commits,
            Screen::Branches,
            Screen::Releases,
            Screen::Todos,
        ] {
            state.update(cx, |s, cx| s.set_screen(screen, cx));
            win.render_frame(cx);
            assert!(win.find("studio-main-panel").visible());
            assert!(win.find("studio-panel-breadcrumb").visible());
        }

        // Clicking project segment in breadcrumb returns to ProjectOverview.
        state.update(cx, |s, cx| s.set_screen(Screen::Branches, cx));
        win.render_frame(cx);
        win.click("ns-seg-1", cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::ProjectOverview);

        // MergeRequests renders its own dynamic !iid breadcrumb instead of duplicating the shell bar.
        state.update(cx, |s, cx| s.set_screen(Screen::MergeRequests, cx));
        win.render_frame(cx);
        assert!(win.try_find("studio-panel-breadcrumb").is_none());
        assert!(win.find("mr-breadcrumb-bar").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn mouse_side_buttons_navigate_back_and_forward_and_respect_modal_guards(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    let send_nav_mouse = |win: &mut gpui_kit::Window, dir: NavigationDirection, cx: &mut gpui_kit::App| {
        win.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Navigate(dir),
                position: point(px(700.), px(450.)),
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
    };

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| {
            s.select_project(proj, cx);
            s.set_screen(Screen::MergeRequests, cx);
            s.set_screen(Screen::Pipelines, cx);
            s.set_screen(Screen::Branches, cx);
        });
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::Branches);

        // Mouse side Back button steps backward through tab history.
        send_nav_mouse(win, NavigationDirection::Back, cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::Pipelines);

        send_nav_mouse(win, NavigationDirection::Back, cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::MergeRequests);

        // Mouse side Forward button steps forward through tab history.
        send_nav_mouse(win, NavigationDirection::Forward, cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::Pipelines);

        send_nav_mouse(win, NavigationDirection::Forward, cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::Branches);

        // Active alert dialog blocks mouse navigation.
        win.open_alert_dialog(cx, |alert, _, _| alert.title("Confirm"));
        win.render_frame(cx);
        assert!(win.has_active_dialog(cx));
        send_nav_mouse(win, NavigationDirection::Back, cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::Branches);
        win.close_all_dialogs(cx);
        win.render_frame(cx);

        // Open Software Update modal blocks mouse navigation.
        state.update(cx, |s, cx| s.open_update_modal(cx));
        win.render_frame(cx);
        send_nav_mouse(win, NavigationDirection::Back, cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::Branches);
        state.update(cx, |s, cx| { s.close_update_modal(cx); });
        win.render_frame(cx);

        // Once modals close, mouse Back works again.
        send_nav_mouse(win, NavigationDirection::Back, cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).active_tab().screen, Screen::Pipelines);
    })
    .unwrap();
}

#[gpui_kit::test]
fn arc_spinner_renders_across_busy_chrome_and_live_ci_states(cx: &mut TestAppContext) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        let proj = state.read(cx).projects[0].clone();
        state.update(cx, |s, cx| {
            s.select_project(proj, cx);
            s.busy = true;
            s.open_update_modal(cx);
            s.update.phase = gitlab_for_mac::gpui_app::state::UpdatePhase::Checking;
            cx.notify();
        });
        win.render_frame(cx);
        assert!(win.find("update-modal-card").visible());

        // Advance frame to exercise animated canvas painting across both busy chrome & modal.
        win.draw(cx).clear(cx);
        state.update(cx, |s, cx| {
            s.close_update_modal(cx);
            s.busy = false;
            cx.notify();
        });
        win.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn studio_blooms_right_rail_and_workspace_panel_match_gitlab_studio_layout(
    cx: &mut TestAppContext,
) {
    let (window, shell) = mount_shell(cx);
    cx.update_window(window, |_, win, cx| {
        win.render_frame(cx);

        // Default (>= 992px, right panel closed): bloom-side at top-right 350x600, bloom-bottom hidden.
        let side = win.find("studio-bloom-side").bounds();
        assert_eq!(side.top(), px(0.));
        assert_eq!(side.right(), px(1280.));
        assert_eq!(side.size.width, px(BLOOM_SIDE_WIDTH));
        assert_eq!(side.size.height, px(BLOOM_SIDE_HEIGHT));
        assert!(win.try_find("studio-bloom-bottom").is_none());

        // 40px transparent right rail sits flush on the right beside the main rounded panel.
        let rail = win.find("studio-right-rail").bounds();
        let main = win.find("studio-main-panel").bounds();
        assert_eq!(rail.size.width, px(STUDIO_RIGHT_RAIL_WIDTH));
        assert_eq!(rail.right(), px(1280.));
        assert_eq!(main.right(), rail.left());
        assert!(win.try_find("studio-right-panel").is_none());

        // Clicking the right-rail toggle opens the 300px Workspace panel & switches to bloom-bottom.
        win.click("studio-right-rail-toggle", cx);
        win.render_frame(cx);
        assert!(shell.read(cx).is_right_panel_open());

        let right_panel = win.find("studio-right-panel").bounds();
        let main_narrow = win.find("studio-main-panel").bounds();
        assert_eq!(right_panel.size.width, px(STUDIO_RIGHT_PANEL_WIDTH));
        assert_eq!(right_panel.right(), rail.left());
        assert_eq!(right_panel.left() - main_narrow.right(), px(DEFAULT_UI_FONT_SIZE as f32 * 0.5));

        let bottom = win.find("studio-bloom-bottom").bounds();
        assert_eq!(bottom.size.width, px(BLOOM_BOTTOM_WIDTH));
        assert_eq!(bottom.size.height, px(BLOOM_BOTTOM_HEIGHT));
        assert_eq!(bottom.bottom(), px(800.));
        assert_eq!(bottom.right(), px(1280. - BLOOM_BOTTOM_RIGHT_OFFSET));

        // Interactive metric tile in the workspace panel navigates cleanly.
        win.click("rp-metric-todos", cx);
        assert_eq!(shell.read(cx).state().read(cx).active_tab().screen, Screen::Todos);

        // ToggleRightPanel action closes the workspace panel again.
        let focus = shell.read(cx).focus_handle(cx);
        win.focus(&focus, cx);
        win.dispatch_action(Box::new(ToggleRightPanel), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, win, cx| {
        assert!(!shell.read(cx).is_right_panel_open());
        win.render_frame(cx);
        assert!(win.try_find("studio-right-panel").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn studio_bloom_hides_side_below_992px_and_renders_login_bloom(cx: &mut TestAppContext) {
    cx.update(init_app);

    // Narrow viewport (< 992px): bloom-side stays hidden just like `@media (min-width: 992px)`.
    let narrow_win = cx.update(|cx| {
        let hosts = sample_hosts();
        let active = hosts.first().cloned();
        let state = cx.new(|_| AppState::from_parts(hosts, active, sample_projects(), Prefs::default(), "Ready"));
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(900.), px(700.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open narrow shell")
        .0
    });
    cx.update_window(narrow_win, |_, win, cx| {
        win.render_frame(cx);
        assert!(win.find("studio-bloom-layer").visible());
        assert!(win.try_find("studio-bloom-side").is_none());
        assert!(win.try_find("studio-bloom-bottom").is_none());
    })
    .unwrap();

    // Unauthenticated login screen renders centered bottom ambient bloom behind login cards.
    let login_win = cx.update(|cx| {
        let state = cx.new(|_| AppState::from_parts(Vec::new(), None, Vec::new(), Prefs::default(), "Sign in"));
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1280.), px(800.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open login shell")
        .0
    });
    cx.update_window(login_win, |_, win, cx| {
        win.render_frame(cx);
        assert!(win.find("login-bloom-layer").visible());
        let b = win.find("login-bloom-bottom").bounds();
        assert_eq!(b.size.width, px(BLOOM_BOTTOM_WIDTH));
        assert_eq!(b.size.height, px(BLOOM_BOTTOM_HEIGHT));
        assert_eq!(b.bottom(), px(800.));
        assert_eq!(b.center().x, px(640.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn preferences_exposes_bundled_gitlab_sans_and_mono_font_options(cx: &mut TestAppContext) {
    cx.update(init_app);
    let (window, shell) = cx.update(|cx| {
        let hosts = sample_hosts();
        let active = hosts.first().cloned();
        let state = cx.new(|_| AppState::from_parts(hosts, active, sample_projects(), Prefs::default(), "Ready"));
        let bounds = Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(1280.), px(1400.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            move |window, cx| cx.new(|cx| AppShell::new(state.clone(), window, cx)),
        )
        .expect("open tall preferences window")
    });

    cx.update_window(window, |_, win, cx| {
        let state = shell.read(cx).state().clone();
        state.update(cx, |s, cx| s.set_screen(Screen::Preferences, cx));
        win.render_frame(cx);

        // Pajamas defaults (`GitLab Sans` / `GitLab Mono`) appear first; `.SystemUIFont` and `JetBrains Mono` remain selectable right after.
        assert_eq!(state.read(cx).prefs.ui_font_family(), GITLAB_SANS_FONT);
        assert_eq!(state.read(cx).prefs.mono_font_family(), GITLAB_MONO_FONT);
        assert_eq!(cx.theme().font_family.as_ref(), GITLAB_SANS_FONT);
        assert_eq!(cx.theme().mono_font_family.as_ref(), GITLAB_MONO_FONT);
        assert!(win.find("pref-uif-1").visible());
        assert!(win.find("pref-mf-1").visible());

        win.click("pref-uif-1", cx);
        win.click("pref-mf-1", cx);
        win.render_frame(cx);

        assert_eq!(state.read(cx).prefs.ui_font_family(), SYSTEM_UI_FONT);
        assert_eq!(state.read(cx).prefs.mono_font_family(), JETBRAINS_MONO_FONT);
        assert_eq!(cx.theme().font_family.as_ref(), SYSTEM_UI_FONT);
        assert_eq!(cx.theme().mono_font_family.as_ref(), JETBRAINS_MONO_FONT);

        // Switching back to Pajamas defaults clears custom overrides cleanly.
        win.click("pref-uif-0", cx);
        win.click("pref-mf-0", cx);
        win.render_frame(cx);
        assert_eq!(state.read(cx).prefs.ui_font_family, None);
        assert_eq!(state.read(cx).prefs.mono_font_family, None);
        assert_eq!(cx.theme().font_family.as_ref(), GITLAB_SANS_FONT);
        assert_eq!(cx.theme().mono_font_family.as_ref(), GITLAB_MONO_FONT);
    })
    .unwrap();
}

#[gpui_kit::test]
fn phase4_studio_panel_tokens_status_icons_and_spinner_styles_align_with_pajamas_web(
    cx: &mut TestAppContext,
) {
    assert_eq!(STUDIO_PANEL_RADIUS, 16.0);
    assert_eq!(studio_panel_border(true), PajamasTokens::DARK.border_subtle.hsla());
    assert_eq!(studio_panel_border(false), PajamasTokens::LIGHT.border_default.hsla());
    for st in ["success", "failed", "running", "canceled", "manual", "pending", "skipped"] {
        let p = status_icon_path(st);
        assert!(p.starts_with("pajamas/icons/status_"), "expected @gitlab/svgs status path, got {p}");
    }

    for style in [SpinnerStyle::Pajamas, SpinnerStyle::Arc] {
        let prefs = Prefs { spinner_style: Some(style.as_str().into()), ..Prefs::default() };
        let (window, shell) = mount_shell_with_prefs(cx, prefs);
        cx.update_window(window, |_, win, cx| {
            let state = shell.read(cx).state().clone();
            let deep = Project {
                id: 202,
                name: "edge-api".into(),
                path_with_namespace: "org/platform/core/services/edge-api".into(),
                default_branch: Some("main".into()),
                web_url: "https://gitlab.example.com/org/platform/core/services/edge-api".into(),
                last_activity_at: None,
                star_count: 12,
                avatar_url: None,
            };
            state.update(cx, |s, cx| {
                s.select_project(deep, cx);
                s.set_screen(Screen::Pipelines, cx);
                s.busy = true;
                s.active_tab_mut().summary.following_log = true;
                cx.notify();
            });
            win.render_frame(cx);
            assert!(win.find("studio-panel-breadcrumb").visible());
            assert!(win.find("panel-open-web").visible());
            assert!(win.find("topbar-nav-back").visible());
            assert!(win.find("topbar-refresh").visible());
            assert!(win.find("top-issues").visible());
            assert!(win.find("top-mrs").visible());
            assert!(win.find("top-todos").visible());
            assert!(win.find("studio-right-rail-toggle").visible());
            assert!(win.find("studio-right-rail-console").visible());
            // Open 300px right panel and confirm long breadcrumb does not paint over open-web action.
            win.click("studio-right-rail-toggle", cx);
            win.render_frame(cx);
            let bc = win.find("studio-panel-breadcrumb").bounds();
            let web = win.find("panel-open-web").bounds();
            assert!(web.right() <= bc.right(), "panel-open-web clipped: web={web:?}, bc={bc:?}");
            win.click("top-todos", cx);
            assert_eq!(state.read(cx).active_tab().screen, Screen::Todos);
        })
        .unwrap();
    }
}
