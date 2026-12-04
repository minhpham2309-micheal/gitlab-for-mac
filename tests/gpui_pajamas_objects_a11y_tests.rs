//! Headless GPUI verification for Phase 11 Objects, Content, and Accessibility (incl. focus return).

use gpui_kit::{
    component::WindowExt as _, div, point, px, size, AppContext as _, Bounds, Context, FocusHandle,
    InteractiveElement as _, IntoElement, Orientation, ParentElement as _, Render, Role,
    Styled as _, TestAppContext, Toggled, Window, WindowBounds, WindowOptions,
};

use gitlab_for_mac::gpui_app::pajamas::a11y::{
    sr_only, FocusReturnHandle, PajamasA11yExt as _, SkipLink,
};
use gitlab_for_mac::gpui_app::pajamas::charts::{GlPipelineJobItem, GlPipelineStage, GlPipelineStatus};
use gitlab_for_mac::gpui_app::pajamas::components::{GlBadgeVariant, GlModal};
use gitlab_for_mac::gpui_app::pajamas::objects::*;

struct Phase11Harness {
    trigger_focus: FocusHandle,
    main_focus: FocusHandle,
    skip_focus: FocusHandle,
}

impl Render for Phase11Harness {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let job = GlJobSpec {
            id: 4201, name: "cargo-clippy".into(), stage: "verify".into(), status: GlJobStatus::Failed,
            duration_secs: Some(754), coverage_pct: Some(92.4), failure_reason: Some("Clippy warning in lint job.".into()),
            can_retry: true, can_cancel: false, can_play: false, has_artifacts: true,
        };
        let mr = GlMrSpec {
            iid: 38, title: "Add Pajamas objects and a11y suite".into(), draft: true, state: GlMrState::Open,
            source_branch: "feat/pajamas-milestone-2".into(), target_branch: "main".into(),
            approvals: 1, approvals_required: 2, reviewers: vec!["Ada".into(), "Grace".into()],
            pipeline_stages: vec![GlPipelineStage {
                name: "build".into(),
                status: GlPipelineStatus::Success,
                jobs: vec![GlPipelineJobItem { id: "1".into(), name: "compile".into(), status: GlPipelineStatus::Success, actionable: false }],
            }],
            has_conflicts: true, pipeline_creating: false, updated_label: "5 minutes ago".into(),
        };

        div().flex().flex_col().gap(px(8.0))
            .child(SkipLink::new("skip-main", self.skip_focus.clone(), self.main_focus.clone()).render(window, cx))
            .child(div().id("trigger-btn").track_focus(&self.trigger_focus).gl_button_a11y("Open details", Some(false)).child("Trigger"))
            .child(div().id("tab-1").gl_tab_a11y("Overview", true, 1, 3).child("Overview"))
            .child(div().id("disc-1").gl_disclosure_a11y("Toggle findings", true).child("Findings"))
            .child(div().id("chk-1").gl_toggle_a11y(Role::CheckBox, "Enable warnings", Toggled::True).child("Warnings"))
            .child(div().id("grp-1").gl_group_a11y(Role::Toolbar, "Job actions", Orientation::Horizontal).child("Toolbar"))
            .child(div().id("main-area").track_focus(&self.main_focus).gl_landmark_a11y(Role::Main, "Main content", Some("cmd-m"))
                .child(sr_only("sr-note", "Loaded job and merge request previews"))
                .child(GlObjectHeader::new("obj-hdr", "Pipeline", "#9912", "Release verification", "Running", GlBadgeVariant::Info).render(cx))
                .child(GlJobRow::new("job-row", job.clone()).render(cx))
                .child(GlJobObjectCard::new("job-card", job).render(window, cx))
                .child(GlMergeRequestCard::new("mr-card", mr).render(window, cx)))
    }
}

#[gpui_kit::test]
fn phase11_objects_a11y_and_focus_return_on_modal_close(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Light, None, cx);
    });
    let (win, view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            |_, cx| cx.new(|cx| Phase11Harness {
                trigger_focus: cx.focus_handle(),
                main_focus: cx.focus_handle(),
                skip_focus: cx.focus_handle(),
            }),
        ).unwrap()
    });

    cx.update_window(win, |_, window, cx| {
        window.draw(cx).clear(cx);
        let trigger = view.read(cx).trigger_focus.clone();
        window.focus(&trigger, cx);
        assert!(trigger.is_focused(window));

        let ret = FocusReturnHandle::capture(window, cx);
        assert!(ret.has_target());
        GlModal::new("Inspect job").dismissible(true).open(window, cx);
        assert!(window.has_active_dialog(cx));

        window.close_all_dialogs(cx);
        assert!(!window.has_active_dialog(cx));
        assert!(ret.restore(window, cx));
        assert!(trigger.is_focused(window));
    }).unwrap();
}
