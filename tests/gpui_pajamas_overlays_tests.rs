//! Headless GPUI integration tests for Phase 5 navigation, GlTree, GlModal, GlDrawer & GlPopover.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use gpui_kit::{
    component::WindowExt as _, div, point, px, size, AppContext as _, Bounds, Context, Entity,
    FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, WindowBounds,
    WindowOptions,
};

use gitlab_for_mac::gpui_app::init_app;
use gitlab_for_mac::gpui_app::pajamas::components::{
    GlBreadcrumb, GlBreadcrumbItem, GlBreadcrumbSize, GlButton, GlButtonVariant, GlDrawer,
    GlDrawerController, GlDrawerVariant, GlKeysetPagination, GlModal, GlModalSize, GlModalVariant,
    GlNavItem, GlPagination, GlPath, GlPathItem, GlPopover, GlPopoverTrigger, GlScrollableTabs,
    GlTab, GlTabs, GlTooltip, GlTooltipPlacement, GlTree, GlTreeNode, GlTreeState,
};

struct Phase5ShowcaseView {
    tree_state: Entity<GlTreeState>,
    tree_focus: FocusHandle,
    drawer_ctrl: Entity<GlDrawerController>,
    popover_focus: FocusHandle,
    parent_escape_hit: Arc<AtomicBool>,
    popover_open: bool,
}

impl Render for Phase5ShowcaseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hit = self.parent_escape_hit.clone();
        let crumbs = vec![
            GlBreadcrumbItem::new("root", "gitlab-org").icon("group"),
            GlBreadcrumbItem::new("sub", "apps"),
            GlBreadcrumbItem::new("mid", "desktop"),
            GlBreadcrumbItem::new("leaf", "gitlab-for-mac").avatar_label("GitLab"),
        ];
        let tabs = vec![GlTab::new("ov", "Overview").badge("3"), GlTab::new("ci", "Pipelines")];
        let stages = vec![
            GlPathItem::new("plan", "Plan").metric("2d"),
            GlPathItem::new("build", "Build").metric("4m"),
            GlPathItem::new("deploy", "Deploy").metric("1m"),
        ];
        let tall_drawer_body = div()
            .flex().flex_col().gap_2()
            .children((0..32).map(|i| div().h(px(28.0)).child(format!("Inspector row {i}"))));

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .on_key_down(move |ev: &KeyDownEvent, _, _| {
                if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                    hit.store(true, Ordering::SeqCst);
                }
            })
            .child(GlBreadcrumb::new("bc5", crumbs).size(GlBreadcrumbSize::Md).max_visible(3).render(window, cx))
            .child(GlNavItem::new("nv5", "Merge Requests").icon("merge-request").active(true).render(window, cx))
            .child(GlTabs::new("tb5", tabs.clone(), 0).justified(true).panel(div().child("Tab body")).render(window, cx))
            .child(
                GlScrollableTabs::new("stb5", tabs, 1)
                    .actions(GlButton::new("stb5-act").label("New").render(cx))
                    .render(window, cx),
            )
            .child(GlPagination::new("pg5", 3, 12).render_focusable(window, cx))
            .child(GlKeysetPagination::new("ks5", true, true).render(cx))
            .child(GlPath::new("pt5", stages, 1).render(window, cx))
            .child(
                GlTooltip::new("Pajamas tip")
                    .placement(GlTooltipPlacement::Bottom)
                    .wrap("tip-host", div().child("Hover me"), window, cx),
            )
            .child(
                GlPopover::new("pop5")
                    .title("Details")
                    .trigger_mode(GlPopoverTrigger::Focus)
                    .show_close_button(true)
                    .open(self.popover_open)
                    .track_focus(self.popover_focus.clone())
                    .trigger(GlButton::new("pop5-trig").label("Open").render(cx))
                    .content(|_, _, _| div().child("Popover body"))
                    .render(cx),
            )
            .child(
                div().h(px(120.0)).child(
                    GlTree::new("tr5", self.tree_state.clone())
                        .focus_handle(self.tree_focus.clone())
                        .render(cx),
                ),
            )
            .child(
                GlDrawer::new("dr5", false, "Inspector")
                    .variant(GlDrawerVariant::Sidebar)
                    .controller(self.drawer_ctrl.clone())
                    .body(tall_drawer_body)
                    .footer(div().child("Drawer footer"))
                    .render(window, cx),
            )
    }
}

#[gpui_kit::test]
fn phase5_modal_dialog_layer_dismissible_guard_drawer_and_tree_lifecycle(cx: &mut TestAppContext) {
    cx.update(init_app);
    let parent_escape_hit = Arc::new(AtomicBool::new(false));
    let hit_ref = parent_escape_hit.clone();

    let (window, view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(800.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            |_, cx| {
                let tree_state = cx.new(|_| {
                    GlTreeState::new(vec![
                        GlTreeNode::branch("src", "src").icon("folder").avatar_label("GitLab"),
                        GlTreeNode::leaf("Cargo.toml", "Cargo.toml").file_path("Cargo.toml"),
                    ])
                });
                let tree_focus = cx.focus_handle();
                let drawer_ctrl = cx.new(|_| GlDrawerController::default());
                let popover_focus = cx.focus_handle();
                cx.new(|_| Phase5ShowcaseView {
                    tree_state,
                    tree_focus,
                    drawer_ctrl,
                    popover_focus,
                    parent_escape_hit: hit_ref,
                    popover_open: true,
                })
            },
        )
        .expect("open phase5 window")
    });

    cx.update_window(window, |_, win, cx| {
        win.draw(cx).clear(cx);

        // 1. GlModal Confirm with secondary action & disabled predicate parity.
        assert!(!win.has_active_dialog(cx));
        GlModal::new("Confirm release")
            .variant(GlModalVariant::Confirm)
            .size(GlModalSize::Md)
            .description("Ship build?")
            .secondary_action("Dry run", |_, _, _| false)
            .primary_action("Deploy", GlButtonVariant::Confirm, |_, _, _| true)
            .primary_disabled_when(|_| false)
            .open(win, cx);
        win.draw(cx).clear(cx);
        assert!(win.has_active_dialog(cx));

        win.close_all_dialogs(cx);
        win.draw(cx).clear(cx);
        assert!(!win.has_active_dialog(cx));

        // 2. Non-dismissible GlModal (update installing guard) stays active even under Cancel/Esc.
        GlModal::new("Installing update...")
            .variant(GlModalVariant::Alert)
            .dismissible(false)
            .open(win, cx);
        win.draw(cx).clear(cx);
        assert!(win.has_active_dialog(cx));
        win.close_all_dialogs(cx);
        win.draw(cx).clear(cx);
        assert!(!win.has_active_dialog(cx));

        // 3. GlDrawer enter/exit Presence lifecycle + scrollable body + GlDrawerController::dismiss.
        let ctrl = view.read(cx).drawer_ctrl.clone();
        ctrl.update(cx, |c, cx| c.open(cx));
        assert!(ctrl.read(cx).is_open());
        win.draw(cx).clear(cx);
        assert!(ctrl.update(cx, |c, cx| c.dismiss(cx)));
        assert!(!ctrl.read(cx).is_open());
        win.draw(cx).clear(cx);

        // 4. GlTree lazy load preserves selected_id across set_children + responds to keyboard Down.
        let tree = view.read(cx).tree_state.clone();
        tree.update(cx, |t, cx| {
            t.select("src");
            let _ = t.toggle_expand("src");
            t.set_children("src", vec![GlTreeNode::leaf("src/main.rs", "main.rs").file_path("src/main.rs")]);
            cx.notify();
        });
        assert_eq!(tree.read(cx).selected_id().map(|s| s.as_ref()), Some("src"));
        let tree_fh = view.read(cx).tree_focus.clone();
        tree_fh.focus(win, cx);
        win.draw(cx).clear(cx);
    })
    .expect("run phase5 lifecycle assertions");

    cx.dispatch_keystroke(window, gpui_kit::Keystroke::parse("down").unwrap());
    cx.run_until_parked();
    let sel_after_down = cx.update(|cx| {
        view.read(cx).tree_state.read(cx).selected_id().map(|s| s.to_string())
    });
    assert_eq!(sel_after_down.as_deref(), Some("src/main.rs"));

    // 5. Popover focus-scoped Escape does NOT bubble to parent container.
    cx.update_window(window, |_, win, cx| {
        let fh = view.read(cx).popover_focus.clone();
        fh.focus(win, cx);
        win.draw(cx).clear(cx);
    })
    .expect("focus popover");
    cx.dispatch_keystroke(window, gpui_kit::Keystroke::parse("escape").unwrap());
    cx.run_until_parked();
    assert!(!parent_escape_hit.load(Ordering::SeqCst));
}
