//! Pajamas spacing scale (32 steps) and responsive layout breakpoints.

use gpui_kit::{px, Pixels};

use crate::gpui_app::pajamas::tokens::SPACING_SCALE_STEPS;

/// Pajamas spacing scale compiled from `@gitlab/ui` `spacing-scale.*` tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpacingScale;

impl SpacingScale {
    pub const S0: f32 = 0.0;
    pub const S1: f32 = 2.0;
    pub const S2: f32 = 4.0;
    pub const S2_5: f32 = 6.0;
    pub const S3: f32 = 8.0;
    pub const S4: f32 = 12.0;
    pub const S5: f32 = 16.0;
    pub const S6: f32 = 24.0;
    pub const S7: f32 = 32.0;
    pub const S8: f32 = 40.0;
    pub const S9: f32 = 48.0;
    pub const S10: f32 = 56.0;
    pub const S11: f32 = 64.0;
    pub const S11_5: f32 = 72.0;
    pub const S12: f32 = 80.0;
    pub const S13: f32 = 96.0;

    /// All 32 compiled `(step_name, px_value)` entries from `tokens.json`.
    pub fn all_steps() -> &'static [(&'static str, f32)] {
        SPACING_SCALE_STEPS
    }

    /// Look up any spacing step by Pajamas key suffix (for example `"3"` or `"2-5"`).
    pub fn step_px(step: &str) -> Option<Pixels> {
        SPACING_SCALE_STEPS
            .iter()
            .find(|(k, _)| *k == step)
            .map(|(_, val)| px(*val))
    }

    pub fn px(val: f32) -> Pixels {
        px(val)
    }
}

/// Pajamas responsive breakpoints (`sm 576 / md 768 / lg 992 / xl 1200`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Breakpoint {
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
}

impl Breakpoint {
    pub const SM_PX: f32 = 576.0;
    pub const MD_PX: f32 = 768.0;
    pub const LG_PX: f32 = 992.0;
    pub const XL_PX: f32 = 1200.0;

    pub const fn min_width_px(self) -> f32 {
        match self {
            Self::Xs => 0.0,
            Self::Sm => Self::SM_PX,
            Self::Md => Self::MD_PX,
            Self::Lg => Self::LG_PX,
            Self::Xl => Self::XL_PX,
        }
    }

    /// Classify a container/window width into its active Pajamas breakpoint.
    pub fn from_width(width_px: f32) -> Self {
        if width_px >= Self::XL_PX {
            Self::Xl
        } else if width_px >= Self::LG_PX {
            Self::Lg
        } else if width_px >= Self::MD_PX {
            Self::Md
        } else if width_px >= Self::SM_PX {
            Self::Sm
        } else {
            Self::Xs
        }
    }

    /// Standard Pajamas max content container width for limited-width pages.
    pub const fn limited_container_max_px(self) -> f32 {
        match self {
            Self::Xs => 540.0,
            Self::Sm => 576.0,
            Self::Md => 768.0,
            Self::Lg => 990.0,
            Self::Xl => 1280.0,
        }
    }

    /// Standard Pajamas 12-column grid gutter width in pixels.
    pub const fn grid_gutter_px(self) -> f32 {
        match self {
            Self::Xs | Self::Sm => 16.0,
            Self::Md | Self::Lg | Self::Xl => 24.0,
        }
    }
}
