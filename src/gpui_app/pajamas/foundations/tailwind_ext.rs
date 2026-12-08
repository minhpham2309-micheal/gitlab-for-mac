//! Pajamas CSS & Tailwind utility extensions (`PajamasStyledExt`) for GPUI `Styled` elements.
//!
//! Maps all 15 Pajamas utility categories (layout, flex/grid, spacing, sizing,
//! typography, backgrounds, borders, radius, shadows/elevation, opacity,
//! position/overflow, interactivity, semantic text, semantic surfaces, focus rings)
//! onto compiled `PajamasTokens`.

use gpui_kit::{px, Styled};

use crate::gpui_app::pajamas::foundations::border_elevation::{
    BorderRadius, BorderWidth, FocusRing, ShadowLevel,
};
use crate::gpui_app::pajamas::foundations::spacing_layout::SpacingScale;
use crate::gpui_app::pajamas::foundations::typography::{
    apply_mono_text, apply_ui_text, FontWeightToken, TypeScale,
};
use crate::gpui_app::pajamas::tokens::PajamasTokens;

/// Composable Pajamas `gl-*` style helper methods for any GPUI [`Styled`] element.
pub trait PajamasStyledExt: Styled + Sized {
    // 1. Spacing (padding & margin on Pajamas spacing-scale)
    fn gl_p(self, px_val: f32) -> Self {
        self.p(SpacingScale::px(px_val))
    }

    fn gl_px(self, px_val: f32) -> Self {
        self.px(SpacingScale::px(px_val))
    }

    fn gl_py(self, px_val: f32) -> Self {
        self.py(SpacingScale::px(px_val))
    }

    fn gl_m(self, px_val: f32) -> Self {
        self.m(SpacingScale::px(px_val))
    }

    fn gl_gap(self, px_val: f32) -> Self {
        self.gap(SpacingScale::px(px_val))
    }

    // 2. Layout & Flex
    fn gl_flex_row(self, gap_px: f32) -> Self {
        self.flex().flex_row().items_center().gap(px(gap_px))
    }

    fn gl_flex_col(self, gap_px: f32) -> Self {
        self.flex().flex_col().gap(px(gap_px))
    }

    // 3. Sizing
    fn gl_size(self, px_val: f32) -> Self {
        self.size(px(px_val))
    }

    // 4. Typography (UI & Mono)
    fn gl_text_scale(self, scale: TypeScale, weight: FontWeightToken) -> Self {
        apply_ui_text(self, scale, weight)
    }

    fn gl_text_mono(self, scale: TypeScale) -> Self {
        apply_mono_text(self, scale)
    }

    // 5. Semantic Surfaces / Backgrounds
    fn gl_bg_default(self, dark: bool) -> Self {
        self.bg(PajamasTokens::for_mode(dark).bg_default.hsla())
    }

    fn gl_bg_subtle(self, dark: bool) -> Self {
        self.bg(PajamasTokens::for_mode(dark).bg_subtle.hsla())
    }

    fn gl_bg_strong(self, dark: bool) -> Self {
        self.bg(PajamasTokens::for_mode(dark).bg_strong.hsla())
    }

    fn gl_bg_overlap(self, dark: bool) -> Self {
        self.bg(PajamasTokens::for_mode(dark).bg_overlap.hsla())
    }

    // 6. Semantic Text Colors
    fn gl_text_default(self, dark: bool) -> Self {
        self.text_color(PajamasTokens::for_mode(dark).text_default.hsla())
    }

    fn gl_text_strong(self, dark: bool) -> Self {
        self.text_color(PajamasTokens::for_mode(dark).text_strong.hsla())
    }

    fn gl_text_subtle(self, dark: bool) -> Self {
        self.text_color(PajamasTokens::for_mode(dark).text_subtle.hsla())
    }

    fn gl_text_danger(self, dark: bool) -> Self {
        self.text_color(PajamasTokens::for_mode(dark).text_danger.hsla())
    }

    fn gl_text_success(self, dark: bool) -> Self {
        self.text_color(PajamasTokens::for_mode(dark).text_success.hsla())
    }

    // 7. Borders & 8. Border Radius
    fn gl_border(self, width: BorderWidth, dark: bool) -> Self {
        self.border(width.px())
            .border_color(PajamasTokens::for_mode(dark).border_default.hsla())
    }

    fn gl_border_subtle(self, dark: bool) -> Self {
        self.border_1()
            .border_color(PajamasTokens::for_mode(dark).border_subtle.hsla())
    }

    fn gl_rounded(self, radius: BorderRadius) -> Self {
        self.rounded(radius.px())
    }

    // 9. Elevation & Shadows
    fn gl_shadow(self, level: ShadowLevel, dark: bool) -> Self {
        self.shadow(level.box_shadows(dark))
    }

    // 10. Focus Ring
    fn gl_focus_ring(self, dark: bool) -> Self {
        self.shadow(FocusRing::shadows(dark))
    }

    // 11. Opacity
    fn gl_disabled_opacity(self) -> Self {
        self.opacity(0.5)
    }

    // 12. Overflow & 13. Interactivity / Cursor
    fn gl_truncate_container(self) -> Self {
        self.min_w_0().overflow_hidden()
    }

    fn gl_interactive_pointer(self) -> Self {
        self.cursor_pointer()
    }

    // 14. Position
    fn gl_relative(self) -> Self {
        self.relative()
    }

    // 15. Standard Pajamas Card / Surface Preset
    fn gl_surface_card(self, dark: bool) -> Self {
        self.gl_bg_default(dark)
            .gl_border(BorderWidth::W1, dark)
            .gl_rounded(BorderRadius::Xl)
    }
}

impl<E: Styled> PajamasStyledExt for E {}
