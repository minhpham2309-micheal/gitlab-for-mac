//! Four Pajamas animated chevron icons (`ChevronRightDown`, `ChevronLgRightDown`,
//! `ChevronDownUp`, `ChevronLgDownUp`) matching `animated_icon.scss`.

use std::f32::consts::FRAC_PI_2;

use gpui_kit::{App, Bounds, Hsla, IntoElement, Pixels, Window};

use super::{animated_canvas, morph_progress, AnimatedIconProps};
use crate::gpui_app::pajamas::motion::{
    piecewise_linear,
    stroke_path::{paint_polyline, rotate_pt, scale_pt},
    DurationToken, PajamasEasing,
};

const BOUNCE_SM: &[(f32, f32)] = &[(0.0, 1.0), (0.16, 1.29), (1.0, 1.0)];
const BOUNCE_LG: &[(f32, f32)] = &[(0.0, 1.0), (0.16, 1.27), (1.0, 1.0)];

fn paint_right_down(
    bounds: Bounds<Pixels>,
    progress: f32,
    large: bool,
    color: Hsla,
    window: &mut Window,
) {
    let angle = progress * FRAC_PI_2;
    let center = (8.0, 8.0);
    let raw = if large {
        [(6.0, 3.5), (10.5, 8.0), (6.0, 12.5)]
    } else {
        [(6.5, 4.75), (9.75, 8.0), (6.5, 11.25)]
    };
    let rotated = [
        rotate_pt(raw[0], center, angle),
        rotate_pt(raw[1], center, angle),
        rotate_pt(raw[2], center, angle),
    ];
    paint_polyline(&rotated, bounds, 16.0, 1.5, color, window);
}

fn paint_down_up(
    bounds: Bounds<Pixels>,
    progress: f32,
    large: bool,
    color: Hsla,
    window: &mut Window,
) {
    let bounce = piecewise_linear(if large { BOUNCE_LG } else { BOUNCE_SM }, progress);
    let half_w = if large { 4.5 } else { 3.25 };
    let half_h = if large { 2.25 } else { 1.75 };
    // Flip vertical leg height from +half_h (down chevron) to -half_h (up chevron) with bounce.
    let tip_dy = half_h * (1.0 - 2.0 * progress) * bounce;
    let center = (8.0, 8.0);
    let pts = [
        scale_pt((8.0 - half_w, 8.0 - tip_dy), center, 1.0, 1.0),
        (8.0, 8.0 + tip_dy),
        scale_pt((8.0 + half_w, 8.0 - tip_dy), center, 1.0, 1.0),
    ];
    paint_polyline(&pts, bounds, 16.0, 1.5, color, window);
}

/// 1. Small chevron rotating smoothly `0° <-> 90°` (`200ms OutCubic`).
pub struct GlAnimatedChevronRightDownIcon {
    props: AnimatedIconProps,
}

impl GlAnimatedChevronRightDownIcon {
    pub fn new(props: AnimatedIconProps) -> Self {
        Self { props }
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Medium, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_right_down(b, p, false, color, w))
    }
}

/// 2. Large chevron rotating smoothly `0° <-> 90°` (`200ms OutCubic`).
pub struct GlAnimatedChevronLgRightDownIcon {
    props: AnimatedIconProps,
}

impl GlAnimatedChevronLgRightDownIcon {
    pub fn new(props: AnimatedIconProps) -> Self {
        Self { props }
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Medium, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_right_down(b, p, true, color, w))
    }
}

/// 3. Small down-up chevron with `±29%` piecewise bounce (`200ms OutCubic`).
pub struct GlAnimatedChevronDownUpIcon {
    props: AnimatedIconProps,
}

impl GlAnimatedChevronDownUpIcon {
    pub fn new(props: AnimatedIconProps) -> Self {
        Self { props }
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Medium, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_down_up(b, p, false, color, w))
    }
}

/// 4. Large down-up chevron with `±27%` piecewise bounce (`200ms OutCubic`).
pub struct GlAnimatedChevronLgDownUpIcon {
    props: AnimatedIconProps,
}

impl GlAnimatedChevronLgDownUpIcon {
    pub fn new(props: AnimatedIconProps) -> Self {
        Self { props }
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Medium, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_down_up(b, p, true, color, w))
    }
}
