//! Four action animated icons: `Star`, `Todo`, `Notification`, and `Sidebar`.

use std::f32::consts::{FRAC_PI_2, TAU};

use gpui_kit::{App, Bounds, Hsla, IntoElement, Pixels, Window};

use super::{animated_canvas, morph_progress, paint_filled_poly, AnimatedIconProps};
use crate::gpui_app::pajamas::motion::{
    piecewise_linear,
    stroke_path::{paint_partial_stroke, paint_polyline, scale_pt, StrokePolyline},
    DurationToken, PajamasEasing,
};

const STAR_SCALE_KEYFRAMES: &[(f32, f32)] = &[
    (0.0, 1.0),
    (0.35, 0.7),
    (0.7, 1.1),
    (1.0, 1.0),
];

fn star_vertices(scale: f32) -> Vec<(f32, f32)> {
    let center = (8.0, 8.2);
    let (r_out, r_in) = (5.8, 2.45);
    (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { r_out } else { r_in };
            let a = -FRAC_PI_2 + (i as f32 / 10.0) * TAU;
            scale_pt((center.0 + r * a.cos(), center.1 + r * a.sin()), center, scale, scale)
        })
        .collect()
}

fn paint_star(bounds: Bounds<Pixels>, progress: f32, color: Hsla, window: &mut Window) {
    let scale = if progress > 0.0 && progress < 1.0 {
        piecewise_linear(STAR_SCALE_KEYFRAMES, progress)
    } else {
        1.0
    };
    let mut verts = star_vertices(scale);
    let mut fill = color;
    fill.a *= progress.clamp(0.0, 1.0);
    paint_filled_poly(&verts, bounds, 16.0, fill, window);
    if let Some(first) = verts.first().copied() {
        verts.push(first);
    }
    paint_polyline(&verts, bounds, 16.0, 1.35, color, window);
}

fn paint_todo(bounds: Bounds<Pixels>, progress: f32, color: Hsla, window: &mut Window) {
    let frame = [(2.5, 2.5), (13.5, 2.5), (13.5, 13.5), (2.5, 13.5), (2.5, 2.5)];
    paint_polyline(&frame, bounds, 16.0, 1.4, color, window);
    let check = StrokePolyline::from_points(&[(5.0, 8.3), (7.1, 10.4), (11.2, 5.6)]);
    // Draw-in morph matching `-76% -> 0` stroke-dashoffset progression.
    let end = (0.24 + 0.76 * progress).clamp(0.0, 1.0);
    if progress > 0.01 {
        paint_partial_stroke(&check, 0.0, end, bounds, 16.0, 1.5, color, window);
    }
}

fn paint_notification(bounds: Bounds<Pixels>, progress: f32, color: Hsla, window: &mut Window) {
    let bell = [
        (3.5, 11.5),
        (4.5, 10.0),
        (4.5, 6.5),
        (5.5, 4.2),
        (8.0, 3.2),
        (10.5, 4.2),
        (11.5, 6.5),
        (11.5, 10.0),
        (12.5, 11.5),
        (3.5, 11.5),
    ];
    paint_polyline(&bell, bounds, 16.0, 1.35, color, window);
    paint_polyline(&[(6.7, 13.2), (9.3, 13.2)], bounds, 16.0, 1.4, color, window);
    if progress > 0.01 {
        let slash = StrokePolyline::from_points(&[(2.5, 2.5), (13.5, 13.5)]);
        paint_partial_stroke(&slash, 0.0, progress, bounds, 16.0, 1.5, color, window);
    }
}

fn paint_sidebar(bounds: Bounds<Pixels>, progress: f32, color: Hsla, window: &mut Window) {
    let frame = [(2.0, 2.5), (14.0, 2.5), (14.0, 13.5), (2.0, 13.5), (2.0, 2.5)];
    paint_polyline(&frame, bounds, 16.0, 1.35, color, window);
    let rail_x = 5.4 + 1.4 * progress;
    paint_polyline(&[(rail_x, 2.5), (rail_x, 13.5)], bounds, 16.0, 1.35, color, window);
    let bar_w = 1.6 + 1.0 * progress;
    paint_polyline(&[(3.2, 6.0), (3.2 + bar_w, 6.0)], bounds, 16.0, 1.2, color, window);
    paint_polyline(&[(3.2, 9.0), (3.2 + bar_w * 0.8, 9.0)], bounds, 16.0, 1.2, color, window);
}

/// 5. Star icon with `400ms` scale pop (`1 -> 0.7 -> 1.1 -> 1`) and fill morph.
pub struct GlAnimatedStarIcon {
    props: AnimatedIconProps,
}

impl GlAnimatedStarIcon {
    pub fn new(props: AnimatedIconProps) -> Self {
        Self { props }
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Slow, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_star(b, p, color, w))
    }
}

/// 6. To-Do checkbox icon with checkmark `stroke-dashoffset` draw-in (`200ms OutCubic`).
pub struct GlAnimatedTodoIcon {
    props: AnimatedIconProps,
}

impl GlAnimatedTodoIcon {
    pub fn new(props: AnimatedIconProps) -> Self {
        Self { props }
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Medium, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_todo(b, p, color, w))
    }
}

/// 7. Notification bell icon with diagonal mute slash `stroke-dashoffset` draw-in.
pub struct GlAnimatedNotificationIcon {
    props: AnimatedIconProps,
}

impl GlAnimatedNotificationIcon {
    pub fn new(props: AnimatedIconProps) -> Self {
        Self { props }
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Medium, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_notification(b, p, color, w))
    }
}

/// 8. Sidebar toggle icon with rail slide and nav bar width morph (`200ms OutCubic`).
pub struct GlAnimatedSidebarIcon {
    props: AnimatedIconProps,
}

impl GlAnimatedSidebarIcon {
    pub fn new(props: AnimatedIconProps) -> Self {
        Self { props }
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let p = morph_progress(&self.props, DurationToken::Medium, PajamasEasing::OutCubic, window, cx);
        let color = self.props.resolved_color(cx);
        animated_canvas(self.props.size, move |b, w| paint_sidebar(b, p, color, w))
    }
}
