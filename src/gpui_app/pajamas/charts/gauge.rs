//! Pajamas `GlGaugeChart` semicircular arc gauge with threshold segments & `600ms OutCubic` animation.

use std::f32::consts::PI;

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    canvas, div, point, px, AnyElement, App, Bounds, ElementId, Hsla, IntoElement as _,
    ParentElement as _, PathBuilder, Pixels, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::palette::{DataVizHue, DataVizPalette};

/// Threshold split point along `[min, max]` for [`GlGaugeChart`].
#[derive(Debug, Clone, Copy)]
pub struct GlGaugeThreshold { pub up_to: f32, pub color: Hsla }

/// Convert a value within `[min, max]` into semicircular arc angle in radians (`PI` left -> `0` right).
pub fn gauge_angle_rad(value: f32, min: f32, max: f32) -> f32 {
    let span = (max - min).max(f32::EPSILON);
    let frac = ((value - min) / span).clamp(0.0, 1.0);
    PI * (1.0 - frac)
}

/// Pajamas semicircular arc gauge with animated needle (`600ms OutCubic`) honoring Reduce Motion.
pub struct GlGaugeChart {
    id: ElementId,
    value: f32,
    min: f32,
    max: f32,
    label: Option<SharedString>,
    unit: Option<SharedString>,
    thresholds: Vec<GlGaugeThreshold>,
    height_px: f32,
    motion_ctx: MotionContext,
}

impl GlGaugeChart {
    pub fn new(id: impl Into<ElementId>, value: f32, min: f32, max: f32) -> Self {
        Self {
            id: id.into(), value, min, max, label: None, unit: None,
            thresholds: Vec::new(), height_px: 130.0, motion_ctx: MotionContext::default(),
        }
    }
    pub fn label(mut self, l: impl Into<SharedString>) -> Self { self.label = Some(l.into()); self }
    pub fn unit(mut self, u: impl Into<SharedString>) -> Self { self.unit = Some(u.into()); self }
    pub fn thresholds(mut self, t: Vec<GlGaugeThreshold>) -> Self { self.thresholds = t; self }
    pub fn height(mut self, h: f32) -> Self { self.height_px = h.max(80.0); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext { reduce_motion_override: r }; self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let span = (self.max - self.min).max(f32::EPSILON);
        let target_frac = ((self.value - self.min) / span).clamp(0.0, 1.0);
        let anim_frac = if self.motion_ctx.is_reduced(cx) {
            target_frac
        } else {
            let pol = Transition::new(DurationToken::Complex.duration())
                .easing(PajamasEasing::OutCubic.to_gpui_easing())
                .reduced_motion(ReducedMotion::Finish);
            transition(ElementId::NamedChild(self.id.clone().into(), "val".into()), target_frac, pol, window, cx)
        };

        let track_col = t.bg_strong.hsla();
        let needle_col = t.text_heading.hsla();
        let active_col = self
            .thresholds
            .iter()
            .find(|th| self.value <= th.up_to)
            .map(|th| th.color)
            .unwrap_or_else(|| DataVizPalette::step(DataVizHue::Blue, 500, dark));

        let cnv = canvas(
            |_, _, _| (),
            move |b: Bounds<Pixels>, _, w, _| paint_gauge(b, anim_frac, track_col, active_col, needle_col, w),
        )
        .w_full()
        .h(px(self.height_px));

        let val_text = match &self.unit {
            Some(u) => format!("{:.1}{u}", self.value),
            None => format!("{:.1}", self.value),
        };
        let mut wrap = div().flex().flex_col().items_center().gap(px(SpacingScale::S1)).child(cnv)
            .child(div().text_size(TypeScale::S500.px()).font_weight(FontWeightToken::Bold.weight())
                .text_color(t.text_heading.hsla()).child(val_text));
        if let Some(lbl) = self.label {
            wrap = wrap.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(lbl));
        }
        wrap.into_any_element()
    }
}

fn paint_gauge(bounds: Bounds<Pixels>, frac: f32, track: Hsla, active: Hsla, needle: Hsla, window: &mut Window) {
    let w = f32::from(bounds.size.width).max(60.0);
    let h = f32::from(bounds.size.height).max(40.0);
    let cx = f32::from(bounds.origin.x) + w * 0.5;
    let cy = f32::from(bounds.origin.y) + h - 10.0;
    let radius = (w * 0.42).min(h - 18.0).max(20.0);

    stroke_arc((cx, cy, radius), (PI, 0.0), 10.0, track, window);
    let end_angle = PI * (1.0 - frac.clamp(0.0, 1.0));
    if frac > 0.005 {
        stroke_arc((cx, cy, radius), (PI, end_angle), 10.0, active, window);
    }

    let nx = cx + end_angle.cos() * (radius - 6.0);
    let ny = cy - end_angle.sin() * (radius - 6.0);
    let mut pb = PathBuilder::stroke(px(2.5));
    pb.move_to(point(px(cx), px(cy)));
    pb.line_to(point(px(nx), px(ny)));
    if let Ok(path) = pb.build() { window.paint_path(path, needle); }
}

fn stroke_arc((cx, cy, r): (f32, f32, f32), (a0, a1): (f32, f32), width: f32, color: Hsla, window: &mut Window) {
    let steps = 28usize;
    let mut pb = PathBuilder::stroke(px(width));
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let ang = a0 + (a1 - a0) * t;
        let pt = point(px(cx + ang.cos() * r), px(cy - ang.sin() * r));
        if i == 0 { pb.move_to(pt); } else { pb.line_to(pt); }
    }
    if let Ok(path) = pb.build() { window.paint_path(path, color); }
}
