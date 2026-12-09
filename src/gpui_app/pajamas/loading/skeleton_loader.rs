//! Pajamas `GlSkeletonLoader` (`10px` height, `4px` spacing, `[65%, 100%, 85%]` lines,
//! smooth gradient shimmer, finite 3-iter CSS vs indefinite SVG) & 3-card `GlDashboardSkeleton`.

use std::f32::consts::PI;
use std::time::Duration;

use gpui_kit::{
    canvas, div, linear, point, px, size, Animation, AnimationExt as _, AnyElement, App, Bounds,
    ElementId, Hsla, IntoElement as _, PaintQuad, ParentElement as _, Pixels, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, BorderWidth, SpacingScale};
use crate::gpui_app::pajamas::motion::MotionContext;
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _, PajamasTokens};

/// Total shimmer duration matching Pajamas `.animate-skeleton-loader` (`2.5s × 3 = 7.5s`).
pub const SKELETON_TOTAL_DURATION: Duration = Duration::from_millis(7_500);
pub const SKELETON_SWEEP_DURATION: Duration = Duration::from_millis(2_500);
pub const SKELETON_ITERATIONS: u32 = 3;
pub const SKELETON_DEFAULT_LINE_HEIGHT_PX: f32 = 10.0;
pub const SKELETON_DEFAULT_LINE_SPACING_PX: f32 = 4.0;
pub const SKELETON_DEFAULT_WIDTHS: [f32; 3] = [0.65, 1.0, 0.85];

/// Compute shimmer highlight horizontal center fraction (`-0.4..=1.4`) across 3 finite sweeps.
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
    let band_w = (w * 0.45).clamp(32.0, 200.0);
    let band_left = ox + frac * w - band_w * 0.5;
    let strips = 11usize;
    let strip_w = band_w / strips as f32;

    // Smooth feathered gradient shimmer (sin^2 envelope) instead of a hard-edged rectangle.
    for i in 0..strips {
        let sx = (band_left + i as f32 * strip_w).max(ox);
        let ex = (band_left + (i + 1) as f32 * strip_w).min(ox + w);
        if ex <= sx + 0.25 { continue; }
        let u = (i as f32 + 0.5) / strips as f32;
        let bell = (u * PI).sin().powi(2);
        let mut col = shimmer;
        col.a *= bell * 0.85;
        let r_clip = if i == 0 || i + 1 == strips { radius } else { px(0.0) };
        window.paint_quad(PaintQuad {
            bounds: Bounds::new(point(px(sx), bounds.origin.y), size(px(ex - sx), px(h))),
            corner_radii: gpui_kit::Corners::all(r_clip),
            background: col.into(),
            border_widths: gpui_kit::Edges::default(),
            border_color: gpui_kit::transparent_black(),
            border_style: gpui_kit::BorderStyle::Solid,
        });
    }
}

/// Pajamas skeleton placeholder (`10px` lines, `4px` spacing, `[65%, 100%, 85%]` widths).
#[derive(Debug, Clone)]
pub struct GlSkeletonLoader {
    id: ElementId,
    lines: usize,
    line_height_px: f32,
    line_spacing_px: f32,
    width_px: Option<f32>,
    radius: BorderRadius,
    indefinite: bool,
    motion_ctx: MotionContext,
}

impl GlSkeletonLoader {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            lines: 3,
            line_height_px: SKELETON_DEFAULT_LINE_HEIGHT_PX,
            line_spacing_px: SKELETON_DEFAULT_LINE_SPACING_PX,
            width_px: None,
            radius: BorderRadius::Md,
            indefinite: false,
            motion_ctx: MotionContext::system(),
        }
    }

    pub fn lines(mut self, lines: usize) -> Self { self.lines = lines.max(1); self }
    pub fn line_height(mut self, px_val: f32) -> Self { self.line_height_px = px_val.max(4.0); self }
    pub fn line_spacing(mut self, px_val: f32) -> Self { self.line_spacing_px = px_val.max(0.0); self }
    pub fn width(mut self, px_val: f32) -> Self { self.width_px = Some(px_val); self }
    pub fn radius(mut self, radius: BorderRadius) -> Self { self.radius = radius; self }
    /// `false` (default): finite 3-iteration CSS sweep (`7.5s`); `true`: indefinite SVG-mode sweep.
    pub fn indefinite(mut self, indefinite: bool) -> Self { self.indefinite = indefinite; self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r); self
    }

    fn render_bar(&self, base: Hsla, shimmer: Hsla, sweep: Option<f32>, pct_w: f32) -> AnyElement {
        let (h, radius) = (px(self.line_height_px), self.radius.px());
        let bar = match self.width_px {
            Some(w) => div().h(h).w(px(w * pct_w)),
            None => div().h(h).w(gpui_kit::relative(pct_w)),
        };
        bar.child(canvas(|_, _, _| {}, move |b, _, w, _| paint_skeleton_bar(b, base, shimmer, sweep, radius, w)).size_full())
            .into_any_element()
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let base = require_token_color(k::SKELETON_LOADER_BACKGROUND_COLOR, dark);
        let shimmer = require_token_color(k::SKELETON_LOADER_SHIMMER_COLOR, dark);
        let reduced = self.motion_ctx.is_reduced(cx);

        let build_lines = move |this: &Self, sweep: Option<f32>| {
            let mut col = div().w_full().flex().flex_col().gap(px(this.line_spacing_px));
            for i in 0..this.lines {
                let pct = if this.lines == 1 {
                    1.0
                } else {
                    SKELETON_DEFAULT_WIDTHS[i % SKELETON_DEFAULT_WIDTHS.len()]
                };
                col = col.child(this.render_bar(base, shimmer, sweep, pct));
            }
            col
        };

        if reduced {
            return build_lines(&self, None).into_any_element();
        }
        let id = self.id.clone();
        if self.indefinite {
            div().w_full().with_animation(
                id,
                Animation::new(SKELETON_SWEEP_DURATION).repeat().with_easing(linear),
                move |el, delta| el.child(build_lines(&self, Some(-0.4 + delta * 1.8))),
            ).into_any_element()
        } else {
            // Finite 3-iteration sweep (stops cleanly at delta == 1.0).
            div().w_full().with_animation(
                id,
                Animation::new(SKELETON_TOTAL_DURATION).with_easing(linear),
                move |el, delta| el.child(build_lines(&self, skeleton_sweep_fraction(delta))),
            ).into_any_element()
        }
    }
}

/// Pajamas 3-card `GlDashboardSkeleton` placeholder for loading dashboard views.
#[derive(Debug, Clone)]
pub struct GlDashboardSkeleton {
    id: ElementId,
    cards: usize,
    motion_ctx: MotionContext,
}

impl GlDashboardSkeleton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), cards: 3, motion_ctx: MotionContext::system() }
    }
    pub fn cards(mut self, count: usize) -> Self { self.cards = count.max(1); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = PajamasTokens::for_mode(cx.pajamas_is_dark());
        let mut row = div().w_full().flex().items_stretch().gap(px(SpacingScale::S5));
        for idx in 0..self.cards {
            let hdr_id = ElementId::NamedChild(self.id.clone().into(), format!("c{idx}-hdr").into());
            let body_id = ElementId::NamedChild(self.id.clone().into(), format!("c{idx}-body").into());
            row = row.child(
                div()
                    .flex_1().min_w_0().p(px(SpacingScale::S5)).rounded(BorderRadius::Lg.px())
                    .border(BorderWidth::W1.px()).border_color(t.border_default.hsla()).bg(t.bg_default.hsla())
                    .flex().flex_col().gap(px(SpacingScale::S4))
                    .child(GlSkeletonLoader::new(hdr_id).lines(1).line_height(16.0).width(140.0)
                        .reduce_motion_override(self.motion_ctx.reduce_motion_override).render(cx))
                    .child(GlSkeletonLoader::new(body_id).lines(3)
                        .reduce_motion_override(self.motion_ctx.reduce_motion_override).render(cx)),
            );
        }
        row.into_any_element()
    }
}
