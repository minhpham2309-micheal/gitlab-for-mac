//! Pajamas 3-dot loader (`6/8/12/16px` dot diameters, `4×dot` total width, `icon.color.subtle`,
//! and `1400ms ease-in-out` scale keyframes `0%→0, 40%→1, 80%→0, 100%→0`).

use std::f32::consts::TAU;

use gpui_kit::{point, px, Bounds, Hsla, PathBuilder, Pixels, Window};

use crate::gpui_app::pajamas::motion::PajamasEasing;

use super::loading_icon::GlLoadingSize;

/// Exact Pajamas dot diameter (`$gl-loader-dots-size-{sm,md,lg,xl}`: `6 / 8 / 12 / 16px`).
pub const fn dot_diameter_px(size: GlLoadingSize) -> f32 {
    match size {
        GlLoadingSize::Sm => 6.0,
        GlLoadingSize::Md => 8.0,
        GlLoadingSize::Lg => 12.0,
        GlLoadingSize::Xl => 16.0,
    }
}

/// Total width of 3 dots with `dot/2` gaps (`3*dot + 2*(dot/2) = 4*dot`).
pub const fn dots_total_width_px(size: GlLoadingSize) -> f32 {
    dot_diameter_px(size) * 4.0
}

/// Evaluate `@keyframes gl-dots-loader-animation` (`0%, 80%, 100% => 0`, `40% => 1`).
pub fn dots_scale_at(phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    if p < 0.4 {
        PajamasEasing::EaseInOut.sample(p / 0.4)
    } else if p < 0.8 {
        1.0 - PajamasEasing::EaseInOut.sample((p - 0.4) / 0.4)
    } else {
        0.0
    }
}

/// Paint the 3-dot loader (`1400ms` staggered by `0ms / 160ms / 320ms`) across `4×dot` width.
pub(super) fn paint_dots(
    bounds: Bounds<Pixels>,
    size: GlLoadingSize,
    color: Hsla,
    delta: f32,
    window: &mut Window,
) {
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let ox: f32 = bounds.origin.x.into();
    let oy: f32 = bounds.origin.y.into();
    let dot = dot_diameter_px(size).min(h).min(w / 4.0);
    let max_r = dot * 0.5;
    let step = dot * 1.5; // dot width + dot/2 gap
    let start_x = ox + (w - (dot * 4.0)) * 0.5 + max_r;
    let cy = oy + h * 0.5;
    let delays = [0.0_f32, 0.15 / 1.4, 0.30 / 1.4];

    for (idx, lag) in delays.into_iter().enumerate() {
        let scale = dots_scale_at(delta - lag);
        let r = max_r * scale;
        if r < 0.25 {
            continue;
        }
        let cx = start_x + idx as f32 * step;
        let mut pb = PathBuilder::fill();
        for s in 0..16 {
            let a = (s as f32 / 16.0) * TAU;
            let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
            if s == 0 { pb.move_to(pt); } else { pb.line_to(pt); }
        }
        pb.close();
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
    }
}
