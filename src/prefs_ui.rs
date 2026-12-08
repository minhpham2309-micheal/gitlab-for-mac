//! UI appearance, spinner style, and motion preference helpers for [`Prefs`].
//!
//! Pajamas Web defaults when keys are absent in `prefs.json`:
//! - `theme_mode`: `Dark` (`ThemePreference::Dark`)
//! - `spinner_style`: `Pajamas` (`SpinnerStyle::Pajamas` using `GlLoadingIcon`)
//! - `motion_mode`: `System` (`MotionMode::System` following macOS Reduce Motion)
//! - `ui_font_size`: `14`, `ui_font_family`: `"GitLab Sans"`, `mono_font_family`: `"GitLab Mono"`, `radius`: `8`

use serde::{Deserialize, Serialize};

use crate::prefs::Prefs;

pub const DEFAULT_UI_FONT_SIZE: u16 = 14;
pub const MIN_UI_FONT_SIZE: u16 = 12;
pub const MAX_UI_FONT_SIZE: u16 = 22;
pub const DEFAULT_MONO_FONT_SIZE: u16 = 13;
pub const MIN_MONO_FONT_SIZE: u16 = 10;
pub const MAX_MONO_FONT_SIZE: u16 = 22;
pub const DEFAULT_RADIUS: u16 = 8;
pub const DEFAULT_SIDEBAR_WIDTH: u16 = 248;
pub const DEFAULT_PIPELINE_GRAPH_ZOOM: u16 = 100;
pub const MIN_PIPELINE_GRAPH_ZOOM: u16 = 60;
pub const MAX_PIPELINE_GRAPH_ZOOM: u16 = 180;
pub const PIPELINE_GRAPH_ZOOM_STEP: i16 = 10;
pub const DEFAULT_UI_FONT: &str = "GitLab Sans";
pub const DEFAULT_MONO_FONT: &str = "GitLab Mono";

/// Theme selection stored in `prefs.json` (`dark` default when unset, `light`, or `auto`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    Dark,
    Light,
    Auto,
}

impl ThemePreference {
    pub fn from_opt_str(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("light") => Self::Light,
            Some("auto") => Self::Auto,
            _ => Self::Dark,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Auto => "auto",
        }
    }
}

/// Loading indicator style (`pajamas` default matching GitLab Web, or `arc` override).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpinnerStyle {
    Arc,
    #[default]
    Pajamas,
}

impl SpinnerStyle {
    pub fn from_opt_str(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("arc") => Self::Arc,
            _ => Self::Pajamas,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Arc => "arc",
            Self::Pajamas => "pajamas",
        }
    }
}

/// Application motion preference mapped onto `gpui_kit::base::ReduceMotionPreference`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MotionMode {
    #[default]
    System,
    Reduce,
    Allow,
}

impl MotionMode {
    pub fn from_opt_str(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("reduce") => Self::Reduce,
            Some("allow") => Self::Allow,
            _ => Self::System,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Reduce => "reduce",
            Self::Allow => "allow",
        }
    }
}

impl Prefs {
    pub fn theme_preference(&self) -> ThemePreference {
        ThemePreference::from_opt_str(self.theme_mode.as_deref())
    }

    pub fn is_dark(&self) -> bool {
        self.theme_preference() != ThemePreference::Light
    }

    pub fn spinner_style(&self) -> SpinnerStyle {
        SpinnerStyle::from_opt_str(self.spinner_style.as_deref())
    }

    pub fn motion_mode(&self) -> MotionMode {
        MotionMode::from_opt_str(self.motion_mode.as_deref())
    }

    pub fn ui_font_size(&self) -> u16 {
        self.ui_font_size
            .unwrap_or(DEFAULT_UI_FONT_SIZE)
            .clamp(MIN_UI_FONT_SIZE, MAX_UI_FONT_SIZE)
    }

    pub fn ui_font_family(&self) -> &str {
        self.ui_font_family
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_UI_FONT)
    }

    pub fn mono_font_size(&self) -> u16 {
        self.mono_font_size
            .unwrap_or(DEFAULT_MONO_FONT_SIZE)
            .clamp(MIN_MONO_FONT_SIZE, MAX_MONO_FONT_SIZE)
    }

    pub fn mono_font_family(&self) -> &str {
        self.mono_font_family
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_MONO_FONT)
    }

    pub fn radius(&self) -> u16 {
        self.radius.unwrap_or(DEFAULT_RADIUS).min(16)
    }

    pub fn sidebar_width(&self) -> u16 {
        self.sidebar_width
            .unwrap_or(DEFAULT_SIDEBAR_WIDTH)
            .clamp(200, 340)
    }

    pub fn pipeline_graph_zoom(&self) -> u16 {
        self.pipeline_graph_zoom
            .unwrap_or(DEFAULT_PIPELINE_GRAPH_ZOOM)
            .clamp(MIN_PIPELINE_GRAPH_ZOOM, MAX_PIPELINE_GRAPH_ZOOM)
    }

    pub fn reset_ui_defaults(&mut self) {
        self.theme_mode = Some(ThemePreference::Dark.as_str().into());
        self.spinner_style = Some(SpinnerStyle::Pajamas.as_str().into());
        self.motion_mode = Some(MotionMode::System.as_str().into());
        self.sidebar_collapsed = false;
        self.ui_font_size = Some(DEFAULT_UI_FONT_SIZE);
        self.ui_font_family = None;
        self.mono_font_size = Some(DEFAULT_MONO_FONT_SIZE);
        self.mono_font_family = None;
        self.radius = Some(DEFAULT_RADIUS);
        self.sidebar_width = Some(DEFAULT_SIDEBAR_WIDTH);
        self.default_diff_split = false;
        self.default_log_wrap = false;
        self.pipeline_graph_zoom = Some(DEFAULT_PIPELINE_GRAPH_ZOOM);
    }
}
