//! All 13 official GitLab Pajamas animated icons (`GlAnimated*Icon`) painted
//! natively via GPUI `canvas` + `PathBuilder`.
//!
//! Every icon honors both global `App::reduce_motion()` and per-subtree
//! [`MotionContext`] overrides so Catalog toggles stay isolated.

pub mod actions;
pub mod chevrons;
pub mod status;

use std::f32::consts::TAU;

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    canvas, div, App, Bounds, ElementId, Hsla, IntoElement, ParentElement as _, PathBuilder,
    Pixels, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{GlIconSize, GlIconVariant};
use crate::gpui_app::pajamas::motion::{
    stroke_path::map_vb, DurationToken, MotionContext, PajamasEasing,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

pub use self::actions::{
    GlAnimatedNotificationIcon, GlAnimatedSidebarIcon, GlAnimatedStarIcon, GlAnimatedTodoIcon,
};
pub use self::chevrons::{
    GlAnimatedChevronDownUpIcon, GlAnimatedChevronLgDownUpIcon, GlAnimatedChevronLgRightDownIcon,
    GlAnimatedChevronRightDownIcon,
};
pub use self::status::{
    GlAnimatedDuoChatIcon, GlAnimatedLoaderIcon, GlAnimatedSmileIcon, GlAnimatedSortIcon,
    GlAnimatedUploadIcon,
};

/// Canonical names of all 13 Pajamas animated icons from `@gitlab/ui`.
pub const ALL_ANIMATED_ICON_NAMES: &[&str] = &[
    "GlAnimatedChevronRightDownIcon",
    "GlAnimatedChevronLgRightDownIcon",
    "GlAnimatedChevronDownUpIcon",
    "GlAnimatedChevronLgDownUpIcon",
    "GlAnimatedDuoChatIcon",
    "GlAnimatedLoaderIcon",
    "GlAnimatedNotificationIcon",
    "GlAnimatedSidebarIcon",
    "GlAnimatedSmileIcon",
    "GlAnimatedSortIcon",
    "GlAnimatedStarIcon",
    "GlAnimatedTodoIcon",
    "GlAnimatedUploadIcon",
];

/// Shared configuration properties for all 13 `GlAnimated*Icon` components.
#[derive(Debug, Clone)]
pub struct AnimatedIconProps {
    pub id: ElementId,
    pub is_on: bool,
    pub size: GlIconSize,
    pub variant: GlIconVariant,
    pub color_override: Option<Hsla>,
    pub aria_label: Option<SharedString>,
    pub motion_ctx: MotionContext,
}

impl AnimatedIconProps {
    pub fn new(id: impl Into<ElementId>, is_on: bool) -> Self {
        Self {
            id: id.into(),
            is_on,
            size: GlIconSize::Px16,
            variant: GlIconVariant::Default,
            color_override: None,
            aria_label: None,
            motion_ctx: MotionContext::system(),
        }
    }

    pub fn size(mut self, size: GlIconSize) -> Self {
        self.size = size;
        self
    }

    pub fn variant(mut self, variant: GlIconVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color_override = Some(color);
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn reduce_motion_override(mut self, override_reduce: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(override_reduce);
        self
    }

    pub fn resolved_color(&self, cx: &App) -> Hsla {
        self.color_override
            .unwrap_or_else(|| self.variant.color(cx.pajamas_is_dark()))
    }
}

/// Sample morph progress `0.0..=1.0` for `is_on`, honoring local [`MotionContext`].
pub(crate) fn morph_progress(
    props: &AnimatedIconProps,
    duration: DurationToken,
    easing: PajamasEasing,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let target = if props.is_on { 1.0_f32 } else { 0.0_f32 };
    if props.motion_ctx.is_reduced(cx) {
        return target;
    }
    let policy = Transition::new(duration.duration())
        .easing(easing.to_gpui_easing())
        .reduced_motion(ReducedMotion::Finish);
    transition(props.id.clone(), target, policy, window, cx)
}

/// Wrap a vector painter closure into a sized GPUI canvas element.
pub(crate) fn animated_canvas(
    size: GlIconSize,
    paint: impl Fn(Bounds<Pixels>, &mut Window) + 'static,
) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .size(size.px())
        .child(canvas(|_, _, _| {}, move |bounds, _, window, _| paint(bounds, window)).size_full())
}

/// Paint a filled polygon in `viewbox` coordinates.
pub(crate) fn paint_filled_poly(
    pts: &[(f32, f32)],
    bounds: Bounds<Pixels>,
    viewbox: f32,
    color: Hsla,
    window: &mut Window,
) {
    if pts.len() < 3 || color.a <= 0.001 {
        return;
    }
    let mut pb = PathBuilder::fill();
    pb.move_to(map_vb(pts[0], bounds, viewbox));
    for &p in &pts[1..] {
        pb.line_to(map_vb(p, bounds, viewbox));
    }
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Paint a filled circle in `viewbox` coordinates.
pub(crate) fn paint_circle(
    cx: f32,
    cy: f32,
    radius: f32,
    bounds: Bounds<Pixels>,
    viewbox: f32,
    color: Hsla,
    window: &mut Window,
) {
    if radius <= 0.05 || color.a <= 0.001 {
        return;
    }
    let segs = 16usize;
    let pts: Vec<(f32, f32)> = (0..segs)
        .map(|i| {
            let a = (i as f32 / segs as f32) * TAU;
            (cx + radius * a.cos(), cy + radius * a.sin())
        })
        .collect();
    paint_filled_poly(&pts, bounds, viewbox, color, window);
}
