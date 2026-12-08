//! Pajamas semantic headings (`Display`, `H1..=H6`) and Markdown typography scales.

use gpui_kit::{px, FontWeight, Pixels, Styled};

use crate::gpui_app::fonts::GITLAB_SANS_FONT;

use super::typography::{FontWeightToken, TypeScale};

/// Pajamas semantic heading levels (`Display` + `H1..=H6`) matching `heading.*` tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeadingLevel {
    Display,
    H1,
    H2,
    H3,
    H4,
    H5,
    H6,
}

impl HeadingLevel {
    pub const fn scale(self) -> TypeScale {
        match self {
            Self::Display => TypeScale::S800,
            Self::H1 => TypeScale::S700,
            Self::H2 => TypeScale::S600,
            Self::H3 => TypeScale::S500,
            Self::H4 => TypeScale::S400,
            Self::H5 => TypeScale::S300,
            Self::H6 => TypeScale::S200,
        }
    }

    pub fn font_size(self) -> Pixels {
        self.scale().px()
    }

    /// Fluid heading size in pixels matching `heading.*` `clamp(...)` between 768px and 1200px.
    pub fn dynamic_px(self, viewport_width: f32) -> f32 {
        self.scale().dynamic_px(viewport_width)
    }

    pub fn dynamic_font_size(self, viewport_width: f32) -> Pixels {
        px(self.dynamic_px(viewport_width))
    }

    /// Unitless line-height multiplier (`1.125` for `Display`, `1.25` for `H1..=H6`).
    pub const fn line_height_multiplier(self) -> f32 {
        match self {
            Self::Display => 1.125,
            _ => 1.25,
        }
    }

    pub fn line_height(self) -> Pixels {
        px((self.scale().fixed_px() * self.line_height_multiplier()).round())
    }

    pub fn dynamic_line_height(self, viewport_width: f32) -> Pixels {
        px((self.dynamic_px(viewport_width) * self.line_height_multiplier()).round())
    }

    /// Pajamas `letter-spacing.heading` (`-0.01em` for `Display`, `H1`, `H2`; inherited for `H3..=H6`).
    pub const fn letter_spacing_em(self) -> Option<f32> {
        match self {
            Self::Display | Self::H1 | Self::H2 => Some(-0.01),
            Self::H3 | Self::H4 | Self::H5 | Self::H6 => None,
        }
    }

    /// Pajamas `heading.default.margin.top` (`0px`).
    pub const fn margin_top_px(self) -> f32 {
        0.0
    }

    /// Pajamas bottom margin (`24px` / `1.5rem` for `Display`, `16px` / `1rem` for `H1..=H6`).
    pub const fn margin_bottom_px(self) -> f32 {
        match self {
            Self::Display => 24.0,
            _ => 16.0,
        }
    }

    /// Pajamas `font.weight.heading` (`600` = `FontWeightToken::Bold`).
    pub const fn font_weight(self) -> FontWeight {
        FontWeightToken::Bold.weight()
    }
}

/// Apply GitLab Sans heading typography (`font.weight.heading = 600`, scale, line-height) to an element.
pub fn apply_heading<E: Styled>(el: E, level: HeadingLevel) -> E {
    el.font_family(GITLAB_SANS_FONT)
        .text_size(level.font_size())
        .line_height(level.line_height())
        .font_weight(level.font_weight())
}

/// Pajamas Markdown typography presets (`Standard` 16px body vs `Compact` 14px body).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkdownScale {
    Standard,
    Compact,
}

impl MarkdownScale {
    pub const fn body_px(self) -> f32 {
        match self {
            Self::Standard => 16.0,
            Self::Compact => 14.0,
        }
    }

    pub const fn heading_px(self, level: HeadingLevel) -> f32 {
        match (self, level) {
            (Self::Standard, HeadingLevel::Display) => 36.0,
            (Self::Standard, HeadingLevel::H1) => 28.0,
            (Self::Standard, HeadingLevel::H2) => 23.0,
            (Self::Standard, HeadingLevel::H3) => 19.0,
            (Self::Standard, HeadingLevel::H4) => 16.0,
            (Self::Standard, HeadingLevel::H5) => 14.0,
            (Self::Standard, HeadingLevel::H6) => 13.0,
            (Self::Compact, HeadingLevel::Display) => 24.0,
            (Self::Compact, HeadingLevel::H1) => 20.0,
            (Self::Compact, HeadingLevel::H2) => 18.0,
            (Self::Compact, HeadingLevel::H3) => 16.0,
            (Self::Compact, HeadingLevel::H4) => 14.0,
            (Self::Compact, HeadingLevel::H5) => 13.0,
            (Self::Compact, HeadingLevel::H6) => 12.0,
        }
    }
}
