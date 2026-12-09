//! Pajamas `GlLoadingIcon` (Spinner + 3-dot loader): `dark`/`light` color variants,
//! exact `2/3/3/4px` spinner strokes, `Role::Status` + `aria_label`, and continuous spin
//! under `prefers-reduced-motion` per `spinner.md:66`.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

use gpui_kit::{
    canvas, div, linear, point, px, Animation, AnimationExt as _, AnyElement, App, Bounds,
    ElementId, Hsla, InteractiveElement as _, IntoElement as _, ParentElement as _, PathBuilder,
    Pixels, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::arc_spinner::ArcSpinner;
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _};
use crate::prefs::SpinnerStyle;

use super::dots_loader::{dot_diameter_px, dots_total_width_px, paint_dots};

/// Standard Pajamas loading indicator sizes (`sm 16 / md 24 / lg 32 / xl 64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlLoadingSize { #[default] Sm, Md, Lg, Xl }

impl GlLoadingSize {
    pub const fn raw_px(self) -> f32 {
        match self { Self::Sm => 16.0, Self::Md => 24.0, Self::Lg => 32.0, Self::Xl => 64.0 }
    }

    /// Exact Pajamas spinner stroke width (`Sm: 2px, Md: 3px, Lg: 3px, Xl: 4px`).
    pub const fn spinner_stroke_px(self) -> f32 {
        match self { Self::Sm => 2.0, Self::Md | Self::Lg => 3.0, Self::Xl => 4.0 }
    }
}

/// Visual mode of [`GlLoadingIcon`]: rotating track+arc spinner or 3-dot pulse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlLoadingVariant { #[default] Spinner, Dots }

/// Color contrast variant for [`GlLoadingIcon`] (`Dark` default for light/dark theme surfaces, `Light` for dark-only surfaces).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlLoadingColor { #[default] Dark, Light }

fn paint_spinner(
    bounds: Bounds<Pixels>,
    size: GlLoadingSize,
    track_color: Hsla,
    segment_color: Hsla,
    delta: f32,
    window: &mut Window,
) {
    let d: f32 = bounds.size.width.min(bounds.size.height).into();
    if d <= 0.0 { return; }
    let stroke_w = size.spinner_stroke_px().min(d * 0.35);
    let r = ((d - stroke_w) * 0.5).max(1.0);
    let center = bounds.center();
    let radii = point(px(r), px(r));

    for half in 0..2 {
        let a0 = half as f32 * PI;
        let a1 = a0 + PI;
        let mut pb = PathBuilder::stroke(px(stroke_w));
        pb.move_to(point(center.x + px(r * a0.cos()), center.y + px(r * a0.sin())));
        pb.arc_to(radii, px(0.0), false, true, point(center.x + px(r * a1.cos()), center.y + px(r * a1.sin())));
        if let Ok(path) = pb.build() { window.paint_path(path, track_color); }
    }

    let start_a = -FRAC_PI_2 + delta * TAU;
    let end_a = start_a + FRAC_PI_2;
    let mut seg = PathBuilder::stroke(px(stroke_w));
    seg.move_to(point(center.x + px(r * start_a.cos()), center.y + px(r * start_a.sin())));
    seg.arc_to(radii, px(0.0), false, true, point(center.x + px(r * end_a.cos()), center.y + px(r * end_a.sin())));
    if let Ok(path) = seg.build() { window.paint_path(path, segment_color); }
}

/// Pajamas `GlLoadingIcon` supporting Spinner & 3-dot modes, `light` contrast variant, and `ArcSpinner` bridge.
#[derive(Debug, Clone)]
pub struct GlLoadingIcon {
    id: ElementId,
    size: GlLoadingSize,
    variant: GlLoadingVariant,
    color_variant: GlLoadingColor,
    color_override: Option<Hsla>,
    label: SharedString,
}

impl GlLoadingIcon {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: GlLoadingSize::Sm,
            variant: GlLoadingVariant::Spinner,
            color_variant: GlLoadingColor::Dark,
            color_override: None,
            label: "Loading".into(),
        }
    }

    pub fn size(mut self, size: GlLoadingSize) -> Self { self.size = size; self }
    pub fn variant(mut self, variant: GlLoadingVariant) -> Self { self.variant = variant; self }
    pub fn color_variant(mut self, cv: GlLoadingColor) -> Self { self.color_variant = cv; self }
    pub fn light(mut self, is_light: bool) -> Self {
        self.color_variant = if is_light { GlLoadingColor::Light } else { GlLoadingColor::Dark };
        self
    }
    pub fn color(mut self, color: Hsla) -> Self { self.color_override = Some(color); self }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self { self.label = label.into(); self }
    /// Preserved for API compatibility; per Pajamas `spinner.md:66`, loading spinners keep animating under reduced motion.
    pub fn reduce_motion_override(self, _r: Option<bool>) -> Self { self }

    /// Pajamas `spinner.md:66` keeps spinners animating even under `prefers-reduced-motion`.
    pub const fn animates_under_reduce_motion() -> bool { true }

    /// Resolve `(track_color, segment_color)` tokens for `color_variant` and theme mode.
    pub fn resolve_spinner_colors(color_variant: GlLoadingColor, dark: bool) -> (Hsla, Hsla) {
        match color_variant {
            GlLoadingColor::Dark => (
                require_token_color(k::SPINNER_TRACK_COLOR_DEFAULT, dark),
                require_token_color(k::SPINNER_SEGMENT_COLOR_DEFAULT, dark),
            ),
            GlLoadingColor::Light => (
                require_token_color(k::SPINNER_TRACK_COLOR_LIGHT, dark),
                require_token_color(k::SPINNER_SEGMENT_COLOR_LIGHT, dark),
            ),
        }
    }

    /// Render either legacy `ArcSpinner` or Pajamas `GlLoadingIcon` per `prefs.spinner_style()`.
    pub fn render_for_style(self, style: SpinnerStyle, cx: &App) -> AnyElement {
        if style == SpinnerStyle::Arc && self.variant == GlLoadingVariant::Spinner {
            let mut arc = ArcSpinner::new().id(self.id).size_px(self.size.raw_px());
            if let Some(c) = self.color_override { arc = arc.color(c); }
            return arc.into_element();
        }
        self.render(cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let (track, default_seg) = Self::resolve_spinner_colors(self.color_variant, dark);
        let seg = self.color_override.unwrap_or(default_seg);
        let dots_color = self.color_override.unwrap_or_else(|| {
            match self.color_variant {
                GlLoadingColor::Dark => require_token_color(k::ICON_COLOR_SUBTLE, dark),
                GlLoadingColor::Light => require_token_color(k::SPINNER_SEGMENT_COLOR_LIGHT, dark),
            }
        });
        let (size, variant) = (self.size, self.variant);
        let (w_px, h_px, period) = match variant {
            GlLoadingVariant::Spinner => (size.raw_px(), size.raw_px(), Duration::from_millis(600)),
            GlLoadingVariant::Dots => (dots_total_width_px(size), dot_diameter_px(size), Duration::from_millis(1400)),
        };

        // Per Pajamas spinner.md:66 & WCAG 2.2.2 Note 4, spinner keeps animating under prefers-reduced-motion.
        div()
            .id(self.id.clone())
            .role(Role::Status)
            .aria_label(self.label)
            .flex_shrink_0()
            .w(px(w_px))
            .h(px(h_px))
            .child(div().size_full().with_animation(
                ElementId::NamedChild(self.id.into(), "anim".into()),
                Animation::new(period).repeat_synced().with_easing(linear),
                move |el, delta| {
                    el.child(canvas(|_, _, _| {}, move |b, _, w, _| match variant {
                        GlLoadingVariant::Spinner => paint_spinner(b, size, track, seg, delta, w),
                        GlLoadingVariant::Dots => paint_dots(b, size, dots_color, delta, w),
                    }).size_full())
                },
            ))
            .into_any_element()
    }
}
