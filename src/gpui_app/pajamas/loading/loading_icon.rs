//! Pajamas `GlLoadingIcon` (Spinner + 3-dot loader) with `SpinnerStyle` bridge
//! preserving backwards-compatible `ArcSpinner` selection.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

use gpui_kit::{
    canvas, div, linear, point, px, Animation, AnimationExt as _, AnyElement, App, Bounds,
    ElementId, Hsla, IntoElement as _, ParentElement as _, PathBuilder, Pixels, Styled as _,
    Window,
};

use crate::gpui_app::arc_spinner::ArcSpinner;
use crate::gpui_app::pajamas::motion::{MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _, PajamasTokens};
use crate::prefs::SpinnerStyle;

/// Standard Pajamas loading indicator sizes (`sm 16 / md 24 / lg 32 / xl 64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlLoadingSize {
    #[default]
    Sm,
    Md,
    Lg,
    Xl,
}

impl GlLoadingSize {
    pub const fn raw_px(self) -> f32 {
        match self {
            Self::Sm => 16.0,
            Self::Md => 24.0,
            Self::Lg => 32.0,
            Self::Xl => 64.0,
        }
    }
}

/// Visual mode of [`GlLoadingIcon`]: rotating track+arc spinner or 3-dot pulse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlLoadingVariant {
    #[default]
    Spinner,
    Dots,
}

fn paint_spinner(
    bounds: Bounds<Pixels>,
    track_color: Hsla,
    segment_color: Hsla,
    delta: f32,
    window: &mut Window,
) {
    let d: f32 = bounds.size.width.min(bounds.size.height).into();
    if d <= 0.0 {
        return;
    }
    let stroke_w = (d * 0.125).clamp(2.0, 4.0);
    let r = ((d - stroke_w) * 0.5).max(1.0);
    let center = bounds.center();
    let radii = point(px(r), px(r));

    // Full static track ring (two 180° arcs for exact PathBuilder closure).
    for half in 0..2 {
        let a0 = half as f32 * PI;
        let a1 = a0 + PI;
        let mut pb = PathBuilder::stroke(px(stroke_w));
        pb.move_to(point(center.x + px(r * a0.cos()), center.y + px(r * a0.sin())));
        pb.arc_to(radii, px(0.0), false, true, point(center.x + px(r * a1.cos()), center.y + px(r * a1.sin())));
        if let Ok(path) = pb.build() {
            window.paint_path(path, track_color);
        }
    }

    // Active 90° rotating indicator segment.
    let start_a = -FRAC_PI_2 + delta * TAU;
    let end_a = start_a + FRAC_PI_2;
    let mut seg = PathBuilder::stroke(px(stroke_w));
    seg.move_to(point(center.x + px(r * start_a.cos()), center.y + px(r * start_a.sin())));
    seg.arc_to(radii, px(0.0), false, true, point(center.x + px(r * end_a.cos()), center.y + px(r * end_a.sin())));
    if let Ok(path) = seg.build() {
        window.paint_path(path, segment_color);
    }
}

fn paint_dots(bounds: Bounds<Pixels>, color: Hsla, delta: f32, reduced: bool, window: &mut Window) {
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let ox: f32 = bounds.origin.x.into();
    let oy: f32 = bounds.origin.y.into();
    let base_r = (h * 0.16).clamp(2.0, 6.0);
    let delays = [0.0_f32, 0.15 / 1.4, 0.30 / 1.4];
    for (idx, lag) in delays.into_iter().enumerate() {
        let phase = (delta - lag).rem_euclid(1.0);
        let pulse = if reduced {
            0.75
        } else {
            let tri = if phase < 0.5 { phase * 2.0 } else { (1.0 - phase) * 2.0 };
            0.35 + 0.65 * PajamasEasing::EaseInOut.sample(tri)
        };
        let cx = ox + w * (0.2 + idx as f32 * 0.3);
        let cy = oy + h * 0.5;
        let r = base_r * (0.65 + 0.35 * pulse);
        let mut c = color;
        c.a *= pulse;
        let mut pb = PathBuilder::fill();
        for s in 0..14 {
            let a = (s as f32 / 14.0) * TAU;
            let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
            if s == 0 { pb.move_to(pt); } else { pb.line_to(pt); }
        }
        pb.close();
        if let Ok(path) = pb.build() {
            window.paint_path(path, c);
        }
    }
}

/// Pajamas `GlLoadingIcon` supporting Spinner & 3-dot modes plus `ArcSpinner` bridge.
#[derive(Debug, Clone)]
pub struct GlLoadingIcon {
    id: ElementId,
    size: GlLoadingSize,
    variant: GlLoadingVariant,
    color_override: Option<Hsla>,
    motion_ctx: MotionContext,
}

impl GlLoadingIcon {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: GlLoadingSize::Sm,
            variant: GlLoadingVariant::Spinner,
            color_override: None,
            motion_ctx: MotionContext::system(),
        }
    }

    pub fn size(mut self, size: GlLoadingSize) -> Self { self.size = size; self }
    pub fn variant(mut self, variant: GlLoadingVariant) -> Self { self.variant = variant; self }
    pub fn color(mut self, color: Hsla) -> Self { self.color_override = Some(color); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }

    /// Render either legacy `ArcSpinner` or Pajamas `GlLoadingIcon` per `prefs.spinner_style()`.
    pub fn render_for_style(self, style: SpinnerStyle, cx: &App) -> AnyElement {
        if style == SpinnerStyle::Arc && self.variant == GlLoadingVariant::Spinner {
            let mut arc = ArcSpinner::new().id(self.id).size_px(self.size.raw_px());
            if let Some(c) = self.color_override {
                arc = arc.color(c);
            }
            return arc.into_element();
        }
        self.render(cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let track = token_color("spinner.track.color.default", dark).unwrap_or_else(|| t.border_default.hsla());
        let seg = self.color_override.unwrap_or_else(|| {
            token_color("spinner.segment.color.default", dark).unwrap_or_else(|| t.icon_default.hsla())
        });
        let reduced = self.motion_ctx.is_reduced(cx);
        let px_size = self.size.raw_px();
        let period = match self.variant {
            GlLoadingVariant::Spinner => Duration::from_millis(600),
            GlLoadingVariant::Dots => Duration::from_millis(1400),
        };
        let variant = self.variant;

        if reduced {
            return div().flex_shrink_0().size(px(px_size)).child(
                canvas(|_, _, _| {}, move |b, _, w, _| match variant {
                    GlLoadingVariant::Spinner => paint_spinner(b, track, seg, 0.0, w),
                    GlLoadingVariant::Dots => paint_dots(b, seg, 0.0, true, w),
                })
                .size_full(),
            ).into_any_element();
        }
        div().flex_shrink_0().size(px(px_size)).child(div().size_full().with_animation(
            self.id,
            Animation::new(period).repeat_synced().with_easing(linear),
            move |el, delta| {
                el.child(canvas(|_, _, _| {}, move |b, _, w, _| match variant {
                    GlLoadingVariant::Spinner => paint_spinner(b, track, seg, delta, w),
                    GlLoadingVariant::Dots => paint_dots(b, seg, delta, false, w),
                }).size_full())
            },
        )).into_any_element()
    }
}
