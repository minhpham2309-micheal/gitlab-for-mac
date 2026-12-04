//! Pajamas 55-token Data Visualization palette (Light & Dark categorical, sequential, diverging).

use gpui_kit::Hsla;

use crate::gpui_app::pajamas::tokens::{token_color, PajamasTokens};

/// All 11 Pajamas data-viz ramp steps (`50..=950`, 5 hues × 11 steps = 55 tokens).
pub const DATA_VIZ_STEPS: [u16; 11] = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];

/// The 5 official Pajamas data visualization hues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataVizHue { Blue, Orange, Aqua, Green, Magenta }

impl DataVizHue {
    pub const ALL: [Self; 5] = [Self::Blue, Self::Orange, Self::Aqua, Self::Green, Self::Magenta];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Orange => "orange",
            Self::Aqua => "aqua",
            Self::Green => "green",
            Self::Magenta => "magenta",
        }
    }
}

/// Official Pajamas categorical series order (11 accessible colors cycling across all 5 hues).
const CATEGORICAL_KEYS: [&str; 11] = [
    "data-viz.blue.500",
    "data-viz.orange.600",
    "data-viz.aqua.500",
    "data-viz.green.600",
    "data-viz.magenta.500",
    "data-viz.blue.700",
    "data-viz.orange.400",
    "data-viz.aqua.700",
    "data-viz.green.400",
    "data-viz.magenta.700",
    "data-viz.blue.300",
];

/// Accessor for Pajamas categorical, sequential, and diverging chart color palettes.
pub struct DataVizPalette;

impl DataVizPalette {
    /// Resolve one of the 55 compiled `data-viz.<hue>.<step>` tokens for Light or Dark mode.
    pub fn step(hue: DataVizHue, step: u16, dark: bool) -> Hsla {
        let key = format!("data-viz.{}.{step}", hue.slug());
        token_color(&key, dark).unwrap_or_else(|| PajamasTokens::for_mode(dark).btn_confirm_bg.hsla())
    }

    /// Return the `i`-th categorical series color (wraps seamlessly after 11 series).
    pub fn categorical(index: usize, dark: bool) -> Hsla {
        let key = CATEGORICAL_KEYS[index % CATEGORICAL_KEYS.len()];
        token_color(key, dark).unwrap_or_else(|| PajamasTokens::for_mode(dark).btn_confirm_bg.hsla())
    }

    /// Count how many of the 55 `data-viz.<hue>.<step>` tokens exist in compiled tokens.
    pub fn compiled_token_count(dark: bool) -> usize {
        let mut n = 0;
        for hue in DataVizHue::ALL {
            for step in DATA_VIZ_STEPS {
                let key = format!("data-viz.{}.{step}", hue.slug());
                if token_color(&key, dark).is_some() { n += 1; }
            }
        }
        n
    }

    /// Sample a sequential color along `[0.0, 1.0]` across a single hue's 11-step ramp.
    pub fn sequential(hue: DataVizHue, t: f32, dark: bool) -> Hsla {
        let clamped = t.clamp(0.0, 1.0);
        let ix = ((clamped * (DATA_VIZ_STEPS.len() - 1) as f32).round() as usize).min(DATA_VIZ_STEPS.len() - 1);
        let step_ix = if dark { DATA_VIZ_STEPS.len() - 1 - ix } else { ix };
        Self::step(hue, DATA_VIZ_STEPS[step_ix], dark)
    }

    /// Sample a diverging ramp along `[-1.0, 1.0]` (`Orange` negative -> neutral -> `Blue` positive).
    pub fn diverging(t: f32, dark: bool) -> Hsla {
        let clamped = t.clamp(-1.0, 1.0);
        if clamped.abs() < 0.08 {
            return PajamasTokens::for_mode(dark).bg_subtle.hsla();
        }
        if clamped > 0.0 {
            Self::sequential(DataVizHue::Blue, 0.25 + clamped * 0.75, dark)
        } else {
            Self::sequential(DataVizHue::Orange, 0.25 + (-clamped) * 0.75, dark)
        }
    }
}
