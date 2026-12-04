//! Motion Playground & Interactive 13 Animated Icons grid honoring local `MotionContext`.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, IntoElement as _, ParentElement as _,
    Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::*;
use crate::gpui_app::pajamas::components::{GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{
    GlDashboardSkeleton, GlLoadingIcon, GlLoadingSize, GlLoadingVariant, GlProgressBar,
    GlProgressVariant, GlSkeletonLoader,
};
use crate::gpui_app::pajamas::motion::{DurationToken, PajamasEasing};
use crate::gpui_app::pajamas::tokens::PajamasTokens;
use crate::gpui_app::pajamas::utilities::{GlAnimatedNumber, GlConfetti};

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Snapshot of local interactive state for the Catalog Motion playground.
#[derive(Debug, Clone, Copy)]
pub struct MotionPreviewState {
    pub dark: bool,
    pub toggled: bool,
    pub confetti_gen: u64,
    pub reduce_override: Option<bool>,
}

/// Render Motion tokens, all 13 `GlAnimated*Icon` tiles, loaders, skeletons, progress, and confetti.
pub fn render_motion_section(
    state: MotionPreviewState,
    on_toggle_icons: ClickCb,
    on_fire_confetti: ClickCb,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let MotionPreviewState { dark, toggled, confetti_gen, reduce_override } = state;
    let t = PajamasTokens::for_mode(dark);
    let p = |id: &'static str| {
        AnimatedIconProps::new(id, toggled)
            .size(GlIconSize::Px24)
            .color(t.icon_default.hsla())
            .reduce_motion_override(reduce_override)
    };
    let loop_p = |id: &'static str| {
        AnimatedIconProps::new(id, true)
            .size(GlIconSize::Px24)
            .color(t.icon_default.hsla())
            .reduce_motion_override(reduce_override)
    };

    let tiles: Vec<(&'static str, AnyElement)> = vec![
        ("ChevronRightDown", GlAnimatedChevronRightDownIcon::new(p("cat-ai-1")).render(window, cx).into_any_element()),
        ("ChevronLgRightDown", GlAnimatedChevronLgRightDownIcon::new(p("cat-ai-2")).render(window, cx).into_any_element()),
        ("ChevronDownUp", GlAnimatedChevronDownUpIcon::new(p("cat-ai-3")).render(window, cx).into_any_element()),
        ("ChevronLgDownUp", GlAnimatedChevronLgDownUpIcon::new(p("cat-ai-4")).render(window, cx).into_any_element()),
        ("Star", GlAnimatedStarIcon::new(p("cat-ai-5")).render(window, cx).into_any_element()),
        ("Todo", GlAnimatedTodoIcon::new(p("cat-ai-6")).render(window, cx).into_any_element()),
        ("Notification", GlAnimatedNotificationIcon::new(p("cat-ai-7")).render(window, cx).into_any_element()),
        ("Sidebar", GlAnimatedSidebarIcon::new(p("cat-ai-8")).render(window, cx).into_any_element()),
        ("Sort", GlAnimatedSortIcon::new(p("cat-ai-9")).render(window, cx).into_any_element()),
        ("Smile", GlAnimatedSmileIcon::new(p("cat-ai-10")).render(window, cx).into_any_element()),
        ("Upload (loop)", GlAnimatedUploadIcon::new(loop_p("cat-ai-11")).render(cx)),
        ("Loader (loop)", GlAnimatedLoaderIcon::new(loop_p("cat-ai-12")).render(cx)),
        ("DuoChat (loop)", GlAnimatedDuoChatIcon::new(loop_p("cat-ai-13")).render(cx)),
    ];

    let mut icon_grid = div().flex().flex_wrap().gap(px(SpacingScale::S2));
    for (name, el) in tiles {
        icon_grid = icon_grid.child(
            div().w(px(148.0)).p(px(SpacingScale::S3)).rounded(BorderRadius::Md.px())
                .border_1().border_color(t.border_subtle.hsla()).bg(t.bg_default.hsla())
                .flex().flex_col().items_center().gap(px(SpacingScale::S2))
                .child(el)
                .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(name)),
        );
    }

    let mut dur_row = div().flex().flex_wrap().gap(px(SpacingScale::S2));
    for (name, tok) in [
        ("Fast (100ms)", DurationToken::Fast),
        ("Medium (200ms)", DurationToken::Medium),
        ("Slow (400ms)", DurationToken::Slow),
    ] {
        dur_row = dur_row.child(
            div().px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).rounded(BorderRadius::Md.px())
                .border_1().border_color(t.border_subtle.hsla()).bg(t.bg_subtle.hsla())
                .text_size(TypeScale::S100.px()).text_color(t.text_default.hsla())
                .child(format!("{name} · {:?} ({}ms)", PajamasEasing::OutCubic, tok.duration().as_millis())),
        );
    }

    let toggle_btn = GlButton::new("cat-toggle-morph")
        .label(if toggled { "Morph All -> Off" } else { "Morph All -> On" })
        .variant(GlButtonVariant::Confirm).size(GlButtonSize::Small)
        .on_click(move |ev, w, cx| on_toggle_icons(ev, w, cx)).render(cx);
    let confetti_btn = GlButton::new("cat-fire-confetti")
        .label("Trigger GlConfetti").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
        .on_click(move |ev, w, cx| on_fire_confetti(ev, w, cx)).render(cx);

    let loaders = div().flex().items_center().gap(px(SpacingScale::S4))
        .child(GlLoadingIcon::new("cat-ld-sm").size(GlLoadingSize::Sm).reduce_motion_override(reduce_override).render(cx))
        .child(GlLoadingIcon::new("cat-ld-md").size(GlLoadingSize::Md).reduce_motion_override(reduce_override).render(cx))
        .child(GlLoadingIcon::new("cat-ld-lg").size(GlLoadingSize::Lg).reduce_motion_override(reduce_override).render(cx))
        .child(GlLoadingIcon::new("cat-ld-dots").size(GlLoadingSize::Lg).variant(GlLoadingVariant::Dots).reduce_motion_override(reduce_override).render(cx))
        .child(GlAnimatedNumber::new("cat-anim-num", if toggled { 1248.0 } else { 420.0 }).decimal_places(0).reduce_motion_override(reduce_override).render(window, cx));

    let progress = div().flex().flex_col().gap(px(SpacingScale::S2)).w(px(360.0))
        .child(GlProgressBar::new("cat-pb-1", if toggled { 85.0 } else { 42.0 }).variant(GlProgressVariant::Primary).reduce_motion_override(reduce_override).render(window, cx))
        .child(GlProgressBar::new("cat-pb-2", if toggled { 98.0 } else { 64.0 }).variant(GlProgressVariant::Success).reduce_motion_override(reduce_override).render(window, cx));

    div().relative().min_h(px(620.0)).flex().flex_col().gap(px(SpacingScale::S5))
        .child(div().flex().items_center().justify_between()
            .child(div().text_size(TypeScale::S400.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child("Animated Icons (13/13)"))
            .child(div().flex().items_center().gap(px(SpacingScale::S2)).child(toggle_btn).child(confetti_btn)))
        .child(icon_grid)
        .child(dur_row)
        .child(loaders)
        .child(progress)
        .child(GlSkeletonLoader::new("cat-skel").lines(3).reduce_motion_override(reduce_override).render(cx))
        .child(GlDashboardSkeleton::new("cat-dskel").reduce_motion_override(reduce_override).render(cx))
        .child(GlConfetti::new(ElementId::NamedInteger("cat-confetti".into(), confetti_gen), confetti_gen > 0).particle_count(56).reduce_motion_override(reduce_override).render(cx))
        .into_any_element()
}
