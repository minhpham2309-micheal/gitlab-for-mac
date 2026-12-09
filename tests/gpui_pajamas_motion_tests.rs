use gpui_kit::{
    base::{set_reduce_motion_preference, ReduceMotionPreference},
    div, Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window,
};

use gitlab_for_mac::gpui_app::{
    init_app,
    pajamas::{
        animated_icons::{
            AnimatedIconProps, GlAnimatedChevronDownUpIcon, GlAnimatedChevronLgDownUpIcon,
            GlAnimatedChevronLgRightDownIcon, GlAnimatedChevronRightDownIcon,
            GlAnimatedDuoChatIcon, GlAnimatedLoaderIcon, GlAnimatedNotificationIcon,
            GlAnimatedSidebarIcon, GlAnimatedSmileIcon, GlAnimatedSortIcon, GlAnimatedStarIcon,
            GlAnimatedTodoIcon, GlAnimatedUploadIcon,
        },
        loading::{
            GlDashboardSkeleton, GlLoadingColor, GlLoadingIcon, GlLoadingSize, GlLoadingVariant,
            GlProgressBar, GlProgressVariant, GlSkeletonLoader,
        },
        motion::{
            presets::{collapse_motion_reveal, drawer_slide_presence, fade_presence},
            DurationToken, MotionContext,
        },
        utilities::{GlAnimatedNumber, GlConfetti},
    },
    pajamas_theme::apply_theme_from_prefs,
};
use gitlab_for_mac::prefs::{MotionMode, Prefs, SpinnerStyle};

struct MotionShowcaseView {
    is_on: bool,
    local_override: Option<bool>,
}

impl Render for MotionShowcaseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.is_on;
        let ov = self.local_override;
        let mctx = MotionContext::with_override(ov);
        let p = |name: &'static str| AnimatedIconProps::new(name, on).reduce_motion_override(ov);

        let fade = fade_presence("test-fade", on, mctx, window, cx);
        let drawer = drawer_slide_presence("test-drawer", on, mctx, window, cx);
        let _ = (fade.should_render(), drawer.should_render());

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_1()
            .child(GlAnimatedChevronRightDownIcon::new(p("c1")).render(window, cx))
            .child(GlAnimatedChevronLgRightDownIcon::new(p("c2")).render(window, cx))
            .child(GlAnimatedChevronDownUpIcon::new(p("c3")).render(window, cx))
            .child(GlAnimatedChevronLgDownUpIcon::new(p("c4")).render(window, cx))
            .child(GlAnimatedStarIcon::new(p("a1")).render(window, cx))
            .child(GlAnimatedTodoIcon::new(p("a2")).render(window, cx))
            .child(GlAnimatedNotificationIcon::new(p("a3")).render(window, cx))
            .child(GlAnimatedSidebarIcon::new(p("a4")).render(window, cx))
            .child(GlAnimatedSmileIcon::new(p("s1")).render(window, cx))
            .child(GlAnimatedSortIcon::new(p("s2")).render(window, cx))
            .child(GlAnimatedLoaderIcon::new(p("s3")).render(cx))
            .child(GlAnimatedUploadIcon::new(p("s4")).render(cx))
            .child(GlAnimatedDuoChatIcon::new(p("s5")).render(cx))
            .child(
                GlLoadingIcon::new("load-pajamas")
                    .size(GlLoadingSize::Lg)
                    .label("Loading pipeline")
                    .reduce_motion_override(ov)
                    .render_for_style(SpinnerStyle::Pajamas, cx),
            )
            .child(
                GlLoadingIcon::new("load-light")
                    .size(GlLoadingSize::Md)
                    .color_variant(GlLoadingColor::Light)
                    .render(cx),
            )
            .child(
                GlLoadingIcon::new("load-dots")
                    .size(GlLoadingSize::Lg)
                    .variant(GlLoadingVariant::Dots)
                    .reduce_motion_override(ov)
                    .render(cx),
            )
            .child(
                GlLoadingIcon::new("load-arc")
                    .size(GlLoadingSize::Sm)
                    .render_for_style(SpinnerStyle::Arc, cx),
            )
            .child(GlSkeletonLoader::new("sk").lines(3).reduce_motion_override(ov).render(cx))
            .child(GlSkeletonLoader::new("sk-svg").indefinite(true).reduce_motion_override(ov).render(cx))
            .child(GlDashboardSkeleton::new("dsk").reduce_motion_override(ov).render(cx))
            .child(
                GlProgressBar::new("pb-default", if on { 60.0 } else { 20.0 })
                    .aria_label("Upload progress")
                    .reduce_motion_override(ov)
                    .render(window, cx),
            )
            .child(
                GlProgressBar::new("pb", if on { 80.0 } else { 20.0 })
                    .variant(GlProgressVariant::Success)
                    .height(20.0)
                    .reduce_motion_override(ov)
                    .render(window, cx),
            )
            .child(
                GlAnimatedNumber::new("num", if on { 1234.0 } else { 0.0 })
                    .reduce_motion_override(ov)
                    .render(window, cx),
            )
            .child(GlConfetti::new("conf", on).reduce_motion_override(ov).render(cx))
            .child(collapse_motion_reveal(
                "rev",
                on,
                mctx,
                div().child("revealed").into_any_element(),
                window,
                cx,
            ))
    }
}

#[gpui_kit::test]
fn all_13_animated_icons_and_loaders_render_in_on_and_off_states(cx: &mut TestAppContext) {
    cx.update(init_app);
    let (view, cx) = cx.add_window_view(|_, _| MotionShowcaseView {
        is_on: false,
        local_override: None,
    });
    cx.run_until_parked();

    view.update(cx, |v, cx| {
        v.is_on = true;
        cx.notify();
    });
    cx.run_until_parked();

    // Verify local Catalog MotionContext override NEVER mutates global App::reduce_motion(),
    // and GlLoadingIcon keeps animating under reduced motion per Pajamas spinner.md:66.
    cx.update(|_, cx| {
        set_reduce_motion_preference(ReduceMotionPreference::Allow, cx);
        assert!(!cx.reduce_motion());
        assert!(GlLoadingIcon::animates_under_reduce_motion());
    });
    view.update(cx, |v, cx| {
        v.local_override = Some(true);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(!cx.reduce_motion(), "local MotionContext override leaked into global App state");
        assert!(MotionContext::reduced().is_reduced(cx));
        assert_eq!(MotionContext::reduced().effective_duration(DurationToken::Medium, cx).as_millis(), 0);
        assert_eq!(MotionContext::system().effective_duration(DurationToken::Medium, cx).as_millis(), 200);
    });
}

#[gpui_kit::test]
fn prefs_motion_mode_wires_reduce_motion_preference_cleanly(cx: &mut TestAppContext) {
    cx.update(init_app);
    cx.update(|cx| {
        let mut prefs = Prefs { motion_mode: Some(MotionMode::Reduce.as_str().into()), ..Prefs::default() };
        apply_theme_from_prefs(&prefs, cx);
        assert!(cx.reduce_motion(), "MotionMode::Reduce must enable reduce_motion");
        assert_eq!(MotionContext::system().effective_duration(DurationToken::Complex, cx).as_millis(), 0);

        prefs.motion_mode = Some(MotionMode::Allow.as_str().into());
        apply_theme_from_prefs(&prefs, cx);
        assert!(!cx.reduce_motion(), "MotionMode::Allow must disable reduce_motion");
        assert_eq!(MotionContext::system().effective_duration(DurationToken::Complex, cx).as_millis(), 600);
    });
}
