//! Pajamas `GlSkeletonLoader` (`2.5s linear × 3` shimmer) and `GlDashboardSkeleton`.

use std::time::Duration;

use gpui_kit::{
    canvas, div, linear, point, px, size, Animation, AnimationExt as _, AnyElement, App, Bounds,
    ElementId, Hsla, IntoElement as _, PaintQuad, ParentElement as _, Pixels, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, BorderWidth, SpacingScale};
use crate::gpui_app::pajamas::motion::MotionContext;
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _, PajamasTokens};

/// Total shimmer duration matching Pajamas `.animate-skeleton-loader` (`2.5s × 3 = 7.5s`).
pub const SKELETON_TOTAL_DURATION: Duration = Duration::from_millis(7_500);
pub const SKELETON_ITERATIONS: u32 = 3;

/// Compute shimmer highlight horizontal center fraction (`-0.5..=1.5`) across 3 sweeps.
pub fn skeleton_sweep_fraction(normalized_total: f32) -> Option<f32> {
    let t = normalized_total.clamp(0.0, 1.0);
    if t >= 1.0 {
        return None;
    }
    let iter_t = (t * SKELETON_ITERATIONS as f32).fract();
    Some(-0.4 + iter_t * 1.8)
}

fn paint_skeleton_bar(
    bounds: Bounds<Pixels>,
    base: Hsla,
    shimmer: Hsla,
    sweep: Option<f32>,
    radius: Pixels,
    window: &mut Window,
) {
    window.paint_quad(PaintQuad {
        bounds,
        corner_radii: gpui_kit::Corners::all(radius),
        background: base.into(),
        border_widths: gpui_kit::Edges::default(),
        border_color: gpui_kit::transparent_black(),
        border_style: gpui_kit::BorderStyle::Solid,
    });
    let Some(frac) = sweep else { return };
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    let ox: f32 = bounds.origin.x.into();
    let band_w = (w * 0.35).clamp(24.0, 180.0);
    let band_x = (ox + frac * w - band_w * 0.5).max(ox);
    let band_end = (ox + frac * w + band_w * 0.5).min(ox + w);
    if band_end <= band_x + 1.0 {
        return;
    }
    let band = Bounds::new(point(px(band_x), bounds.origin.y), size(px(band_end - band_x), px(h)));
    window.paint_quad(PaintQuad {
        bounds: band,
        corner_radii: gpui_kit::Corners::all(radius),
        background: shimmer.into(),
        border_widths: gpui_kit::Edges::default(),
        border_color: gpui_kit::transparent_black(),
        border_style: gpui_kit::BorderStyle::Solid,
    });
}

/// Pajamas skeleton placeholder supporting single or multi-line shimmer bars.
#[derive(Debug, Clone)]
pub struct GlSkeletonLoader {
    id: ElementId,
    lines: usize,
    line_height_px: f32,
    width_px: Option<f32>,
    radius: BorderRadius,
    motion_ctx: MotionContext,
}

impl GlSkeletonLoader {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            lines: 3,
            line_height_px: 14.0,
            width_px: None,
            radius: BorderRadius::Md,
            motion_ctx: MotionContext::system(),
        }
    }

    pub fn lines(mut self, lines: usize) -> Self { self.lines = lines.max(1); self }
    pub fn line_height(mut self, px_val: f32) -> Self { self.line_height_px = px_val.max(4.0); self }
    pub fn width(mut self, px_val: f32) -> Self { self.width_px = Some(px_val); self }
    pub fn radius(mut self, radius: BorderRadius) -> Self { self.radius = radius; self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }

    fn render_bar(&self, base: Hsla, shimmer: Hsla, sweep: Option<f32>, pct_w: f32) -> AnyElement {
        let h = px(self.line_height_px);
        let radius = self.radius.px();
        let mut bar = div().h(h);
        if let Some(w) = self.width_px {
            bar = bar.w(px(w * pct_w));
        } else {
            bar = bar.w(gpui_kit::relative(pct_w));
        }
        bar.child(
            canvas(|_, _, _| {}, move |b, _, w, _| paint_skeleton_bar(b, base, shimmer, sweep, radius, w))
                .size_full(),
        )
        .into_any_element()
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let base = token_color("skeleton-loader.background.color", dark).unwrap_or_else(|| t.bg_subtle.hsla());
        let shimmer = token_color("skeleton-loader.shimmer.color", dark).unwrap_or_else(|| t.bg_strong.hsla());
        let reduced = self.motion_ctx.is_reduced(cx);
        let widths = [1.0_f32, 0.85, 0.65, 0.92, 0.72];

        let build_lines = move |this: &Self, sweep: Option<f32>| {
            let mut col = div().w_full().flex().flex_col().gap(px(SpacingScale::S3));
            for i in 0..this.lines {
                let pct = widths[i % widths.len()];
                col = col.child(this.render_bar(base, shimmer, sweep, pct));
            }
            col
        };

        if reduced {
            return build_lines(&self, None).into_any_element();
        }
        let id = self.id.clone();
        div().w_full().with_animation(
            id,
            Animation::new(SKELETON_TOTAL_DURATION).repeat().with_easing(linear),
            move |el, delta| el.child(build_lines(&self, skeleton_sweep_fraction(delta))),
        ).into_any_element()
    }
}

/// Pajamas `GlDashboardSkeleton` card placeholder for loading dashboard panels.
#[derive(Debug, Clone)]
pub struct GlDashboardSkeleton {
    id: ElementId,
    motion_ctx: MotionContext,
}

impl GlDashboardSkeleton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), motion_ctx: MotionContext::system() }
    }

    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = PajamasTokens::for_mode(cx.pajamas_is_dark());
        let hdr_id = ElementId::NamedChild(self.id.clone().into(), "hdr".into());
        let body_id = ElementId::NamedChild(self.id.into(), "body".into());
        div()
            .w_full()
            .p(px(SpacingScale::S5))
            .rounded(BorderRadius::Lg.px())
            .border(BorderWidth::W1.px())
            .border_color(t.border_default.hsla())
            .bg(t.bg_default.hsla())
            .flex()
            .flex_col()
            .gap(px(SpacingScale::S4))
            .child(GlSkeletonLoader::new(hdr_id).lines(1).line_height(18.0).width(160.0).reduce_motion_override(self.motion_ctx.reduce_motion_override).render(cx))
            .child(GlSkeletonLoader::new(body_id).lines(3).line_height(12.0).reduce_motion_override(self.motion_ctx.reduce_motion_override).render(cx))
            .into_any_element()
    }
}
