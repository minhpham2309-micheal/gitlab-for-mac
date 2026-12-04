//! Five status & looping animated icons: `Smile`, `Sort`, `Loader`, `Upload`, and `DuoChat`.

use std::f32::consts::{PI, TAU};
use std::time::Duration;

use gpui_kit::{
    canvas, div, linear, Animation, AnimationExt as _, AnyElement, App, Bounds, Hsla,
    IntoElement, ParentElement as _, Pixels, Styled as _, Window,
};

use super::{animated_canvas, morph_progress, paint_circle, paint_filled_poly, AnimatedIconProps};
use crate::gpui_app::pajamas::motion::{
    piecewise_linear,
    stroke_path::{paint_partial_stroke, paint_polyline, rotate_pt, StrokePolyline},
    DurationToken, PajamasEasing,
};

const UPLOAD_ARROW_Y: &[(f32, f32)] = &[
    (0.0, 0.0),
    (0.25, 1.6),
    (0.5, -0.65),
    (0.75, 0.65),
    (1.0, 0.0),
];
const DUO_SPARKLE_SCALE: &[(f32, f32)] = &[(0.0, 0.0), (0.35, 1.0), (0.7, 0.8), (1.0, 0.0)];

fn paint_smile(bounds: Bounds<Pixels>, progress: f32, color: Hsla, window: &mut Window) {
    let ring = StrokePolyline::from_arc(8.0, 8.0, 5.8, 0.0, TAU, 24);
    paint_partial_stroke(&ring, 0.0, 1.0, bounds, 16.0, 1.35, color, window);
    let eye_r = 0.25 + 0.75 * progress;
    let eye_y = 6.6 - 0.8 * progress;
    paint_circle(6.0, eye_y, eye_r, bounds, 16.0, color, window);
    paint_circle(10.0, eye_y, eye_r, bounds, 16.0, color, window);
    let mouth = StrokePolyline::from_cubic((5.3, 9.6), (6.5, 11.4), (9.5, 11.4), (10.7, 9.6), 12);
    let end = (0.35 + 0.65 * progress).clamp(0.0, 1.0);
    paint_partial_stroke(&mouth, 0.0, end, bounds, 16.0, 1.35, color, window);
}

fn paint_sort(bounds: Bounds<Pixels>, progress: f32, color: Hsla, window: &mut Window) {
    let top_len = 7.0 - 4.0 * progress;
    let bot_len = 3.0 + 4.0 * progress;
    paint_polyline(&[(2.0, 4.5), (2.0 + top_len, 4.5)], bounds, 16.0, 1.4, color, window);
    paint_polyline(&[(2.0, 8.0), (7.0, 8.0)], bounds, 16.0, 1.4, color, window);
    paint_polyline(&[(2.0, 11.5), (2.0 + bot_len, 11.5)], bounds, 16.0, 1.4, color, window);
    let center = (11.8, 8.0);
    let angle = progress * PI;
    let shaft = [rotate_pt((11.8, 4.0), center, angle), rotate_pt((11.8, 12.0), center, angle)];
    let head = [
        rotate_pt((9.8, 9.8), center, angle),
        rotate_pt((11.8, 12.0), center, angle),
        rotate_pt((13.8, 9.8), center, angle),
    ];
    paint_polyline(&shaft, bounds, 16.0, 1.4, color, window);
    paint_polyline(&head, bounds, 16.0, 1.4, color, window);
}

fn paint_loader_dots(bounds: Bounds<Pixels>, delta: f32, reduced: bool, color: Hsla, window: &mut Window) {
    let staggers = [0.0_f32, 0.15 / 1.4, 0.30 / 1.4];
    for (idx, lag) in staggers.into_iter().enumerate() {
        let phase = (delta - lag).rem_euclid(1.0);
        let dy = if reduced {
            0.0
        } else if phase < 0.4 {
            -2.4 * (phase / 0.4 * PI).sin()
        } else if phase < 0.55 {
            0.35 * ((phase - 0.4) / 0.15 * PI).sin()
        } else {
            0.0
        };
        paint_circle(4.0 + idx as f32 * 4.0, 8.5 + dy, 1.45, bounds, 16.0, color, window);
    }
}

fn paint_upload(bounds: Bounds<Pixels>, delta: f32, reduced: bool, color: Hsla, window: &mut Window) {
    let tray = [(3.0, 10.5), (3.0, 13.0), (13.0, 13.0), (13.0, 10.5)];
    paint_polyline(&tray, bounds, 16.0, 1.4, color, window);
    let dy = if reduced { 0.0 } else { piecewise_linear(UPLOAD_ARROW_Y, delta) };
    let shaft = StrokePolyline::from_points(&[(8.0, 10.4 + dy * 0.4), (8.0, 3.2 + dy)]);
    let draw_end = if reduced { 1.0 } else { (0.35 + 0.65 * (delta * PI).sin()).clamp(0.2, 1.0) };
    paint_partial_stroke(&shaft, 0.0, draw_end, bounds, 16.0, 1.4, color, window);
    let head = [(5.2, 6.0 + dy), (8.0, 3.2 + dy), (10.8, 6.0 + dy)];
    paint_polyline(&head, bounds, 16.0, 1.4, color, window);
}

fn paint_sparkle(cx: f32, cy: f32, r: f32, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    if r <= 0.15 {
        return;
    }
    let inner = r * 0.32;
    let pts = [
        (cx, cy - r),
        (cx + inner, cy - inner),
        (cx + r, cy),
        (cx + inner, cy + inner),
        (cx, cy + r),
        (cx - inner, cy + inner),
        (cx - r, cy),
        (cx - inner, cy - inner),
    ];
    paint_filled_poly(&pts, bounds, 16.0, color, window);
}

fn paint_duo_chat(bounds: Bounds<Pixels>, delta: f32, reduced: bool, color: Hsla, window: &mut Window) {
    let sparkles = [(6.5, 8.5, 4.4, 0.0_f32), (11.5, 4.2, 2.5, 0.25), (12.0, 11.2, 2.0, 0.75)];
    for (cx, cy, base_r, phase_offset) in sparkles {
        let scale = if reduced {
            0.85
        } else {
            piecewise_linear(DUO_SPARKLE_SCALE, (delta + phase_offset).rem_euclid(1.0))
        };
        paint_sparkle(cx, cy, base_r * scale, bounds, color, window);
    }
}

fn looping_canvas(
    props: &AnimatedIconProps,
    period: Duration,
    cx: &App,
    paint: fn(Bounds<Pixels>, f32, bool, Hsla, &mut Window),
) -> AnyElement {
    let color = props.resolved_color(cx);
    let reduced = !props.is_on || props.motion_ctx.is_reduced(cx);
    let size = props.size;
    if reduced {
        return div()
            .flex_shrink_0()
            .size(size.px())
            .child(canvas(|_, _, _| {}, move |b, _, w, _| paint(b, 0.0, true, color, w)).size_full())
            .into_any_element();
    }
    div()
        .flex_shrink_0()
        .size(size.px())
        .child(div().size_full().with_animation(
            props.id.clone(),
            Animation::new(period).repeat_synced().with_easing(linear),
            move |el, delta| {
                el.child(canvas(|_, _, _| {}, move |b, _, w, _| paint(b, delta, false, color, w)).size_full())
            },
        ))
        .into_any_element()
}

/// 9. Smile reaction icon with eye scale/lift and cubic mouth draw-in.
pub struct GlAnimatedSmileIcon { props: AnimatedIconProps }
impl GlAnimatedSmileIcon {
    pub fn new(props: AnimatedIconProps) -> Self { Self { props } }
    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Medium, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_smile(b, p, color, w))
    }
}

/// 10. Sort icon with bar-length swap and arrow flip (`200ms OutCubic`).
pub struct GlAnimatedSortIcon { props: AnimatedIconProps }
impl GlAnimatedSortIcon {
    pub fn new(props: AnimatedIconProps) -> Self { Self { props } }
    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Medium, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_sort(b, p, color, w))
    }
}

/// 11. Loader icon: 3 staggered bouncing circles (`1400ms` loop, static under Reduce Motion).
pub struct GlAnimatedLoaderIcon { props: AnimatedIconProps }
impl GlAnimatedLoaderIcon {
    pub fn new(props: AnimatedIconProps) -> Self { Self { props } }
    pub fn render(self, cx: &App) -> AnyElement {
        looping_canvas(&self.props, Duration::from_millis(1400), cx, paint_loader_dots)
    }
}

/// 12. Upload icon: `2s` infinite upload shaft draw & arrow bounce.
pub struct GlAnimatedUploadIcon { props: AnimatedIconProps }
impl GlAnimatedUploadIcon {
    pub fn new(props: AnimatedIconProps) -> Self { Self { props } }
    pub fn render(self, cx: &App) -> AnyElement {
        looping_canvas(&self.props, Duration::from_secs(2), cx, paint_upload)
    }
}

/// 13. GitLab Duo Chat icon: 3 sparkles `2s` infinite scale keyframes (`0s`, `-0.5s`, `-1.5s`).
pub struct GlAnimatedDuoChatIcon { props: AnimatedIconProps }
impl GlAnimatedDuoChatIcon {
    pub fn new(props: AnimatedIconProps) -> Self { Self { props } }
    pub fn render(self, cx: &App) -> AnyElement {
        looping_canvas(&self.props, Duration::from_secs(2), cx, paint_duo_chat)
    }
}
