//! Pajamas UI typography scales (`100..=800`), font weights, and line heights.

use gpui_kit::{px, FontWeight, Pixels, Styled};

use crate::gpui_app::fonts::{GITLAB_MONO_FONT, GITLAB_SANS_FONT};

pub use super::headings::{apply_heading, HeadingLevel, MarkdownScale};

/// Pajamas UI type scale (`100..=800`) supporting fixed and viewport-fluid sizing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeScale {
    S100,
    S200,
    S300,
    S400,
    S500,
    S600,
    S700,
    S800,
}

impl TypeScale {
    /// Fixed size in pixels matching `@gitlab/ui` `font.size.*-fixed` tokens.
    pub const fn fixed_px(self) -> f32 {
        match self {
            Self::S100 => 12.0,
            Self::S200 => 13.0,
            Self::S300 => 14.0,
            Self::S400 => 16.0,
            Self::S500 => 18.0,
            Self::S600 => 21.0,
            Self::S700 => 24.0,
            Self::S800 => 28.0,
        }
    }

    /// Fluid size interpolated smoothly between `md` (768px) and `xl` (1200px).
    pub fn dynamic_px(self, viewport_width: f32) -> f32 {
        let (min_px, max_px) = match self {
            Self::S100 => (12.0, 12.0),
            Self::S200 => (13.0, 13.0),
            Self::S300 => (14.0, 14.0),
            Self::S400 => (16.0, 16.0),
            Self::S500 => (18.0, 20.0),
            Self::S600 => (21.0, 25.0),
            Self::S700 => (24.0, 30.0),
            Self::S800 => (28.0, 36.0),
        };
        let t = ((viewport_width - 768.0) / (1200.0 - 768.0)).clamp(0.0, 1.0);
        min_px + (max_px - min_px) * t
    }

    pub fn px(self) -> Pixels {
        px(self.fixed_px())
    }

    pub fn line_height_px(self) -> Pixels {
        match self {
            Self::S100 | Self::S200 => px(16.0),
            Self::S300 => px(20.0),
            Self::S400 => px(24.0),
            Self::S500 => px(28.0),
            Self::S600 => px(32.0),
            Self::S700 => px(36.0),
            Self::S800 => px(44.0),
        }
    }
}

/// Pajamas font weight tokens (`font.weight.normal = 400`, `semibold = 500`, `bold = 600`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontWeightToken {
    Normal,
    Medium,
    Semibold,
    Bold,
}

impl FontWeightToken {
    pub const fn weight(self) -> FontWeight {
        match self {
            Self::Normal => FontWeight::NORMAL,
            Self::Medium | Self::Semibold => FontWeight::MEDIUM,
            Self::Bold => FontWeight::SEMIBOLD,
        }
    }
}

/// Pajamas line-height scale (`12px..=52px`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineHeightToken {
    Lh12,
    Lh16,
    Lh20,
    Lh24,
    Lh28,
    Lh32,
    Lh36,
    Lh42,
    Lh44,
    Lh52,
}

impl LineHeightToken {
    pub fn px(self) -> Pixels {
        px(match self {
            Self::Lh12 => 12.0,
            Self::Lh16 => 16.0,
            Self::Lh20 => 20.0,
            Self::Lh24 => 24.0,
            Self::Lh28 => 28.0,
            Self::Lh32 => 32.0,
            Self::Lh36 => 36.0,
            Self::Lh42 => 42.0,
            Self::Lh44 => 44.0,
            Self::Lh52 => 52.0,
        })
    }
}

/// Apply GitLab Sans UI typography styling to any GPUI element.
pub fn apply_ui_text<E: Styled>(el: E, scale: TypeScale, weight: FontWeightToken) -> E {
    el.font_family(GITLAB_SANS_FONT)
        .text_size(scale.px())
        .line_height(scale.line_height_px())
        .font_weight(weight.weight())
}

/// Apply GitLab Mono code typography styling to any GPUI element.
pub fn apply_mono_text<E: Styled>(el: E, scale: TypeScale) -> E {
    el.font_family(GITLAB_MONO_FONT)
        .text_size(scale.px())
        .line_height(scale.line_height_px())
}
