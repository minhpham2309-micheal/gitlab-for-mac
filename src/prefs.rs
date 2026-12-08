use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use crate::prefs_tabs::{
    host_session_key, SavedHostTabs, SavedNavTarget, SavedTab, MAX_CONCURRENT_RESTORES,
    MAX_SAVED_TABS_PER_HOST,
};
pub use crate::prefs_ui::{
    MotionMode, SpinnerStyle, ThemePreference, DEFAULT_MONO_FONT, DEFAULT_MONO_FONT_SIZE,
    DEFAULT_PIPELINE_GRAPH_ZOOM, DEFAULT_RADIUS, DEFAULT_SIDEBAR_WIDTH, DEFAULT_UI_FONT,
    DEFAULT_UI_FONT_SIZE, MAX_MONO_FONT_SIZE, MAX_PIPELINE_GRAPH_ZOOM, MAX_UI_FONT_SIZE,
    MIN_MONO_FONT_SIZE, MIN_PIPELINE_GRAPH_ZOOM, MIN_UI_FONT_SIZE, PIPELINE_GRAPH_ZOOM_STEP,
};
use crate::updater::UpdateChannel;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prefs {
    pub host: Option<String>,
    pub project: Option<String>,
    #[serde(default)]
    pub theme_mode: Option<String>,
    #[serde(default)]
    pub spinner_style: Option<String>,
    #[serde(default)]
    pub motion_mode: Option<String>,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default)]
    pub ui_font_size: Option<u16>,
    #[serde(default)]
    pub ui_font_family: Option<String>,
    #[serde(default)]
    pub mono_font_size: Option<u16>,
    #[serde(default)]
    pub mono_font_family: Option<String>,
    #[serde(default)]
    pub radius: Option<u16>,
    #[serde(default)]
    pub sidebar_width: Option<u16>,
    #[serde(default)]
    pub default_diff_split: bool,
    #[serde(default)]
    pub default_log_wrap: bool,
    #[serde(default)]
    pub pipeline_graph_zoom: Option<u16>,
    #[serde(default)]
    pub pinned_screens: Vec<String>,
    #[serde(default)]
    pub auto_check_updates: Option<bool>,
    #[serde(default)]
    pub realtime_updates: Option<bool>,
    #[serde(default)]
    pub update_channel: UpdateChannel,
    #[serde(default)]
    pub dismissed_update_version: Option<String>,
    #[serde(default)]
    pub update_etag: Option<String>,
    #[serde(default)]
    pub last_update_check_epoch: Option<u64>,
    #[serde(default)]
    pub installed_canary_id: Option<String>,
    #[serde(default)]
    pub signed_in: Option<bool>,
    #[serde(default)]
    pub host_tabs: BTreeMap<String, SavedHostTabs>,
}

impl Prefs {
    pub fn auto_check_updates(&self) -> bool {
        self.auto_check_updates.unwrap_or(true)
    }

    pub fn realtime_updates(&self) -> bool {
        self.realtime_updates.unwrap_or(true)
    }

    pub fn is_signed_in(&self) -> bool {
        self.signed_in.unwrap_or(false)
    }

    pub fn pinned(&self) -> Vec<crate::nav::Screen> {
        let resolved: Vec<_> = self
            .pinned_screens
            .iter()
            .filter_map(|k| crate::nav::Screen::from_key(k))
            .collect();
        if resolved.is_empty() {
            vec![crate::nav::Screen::Issues, crate::nav::Screen::MergeRequests]
        } else {
            resolved
        }
    }
}

pub fn path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("gitlab-for-mac").join("prefs.json"))
}

fn legacy_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("glab-mac").join("prefs.json"))
}

pub fn load() -> Prefs {
    if let Some(p) = path().filter(|p| p.exists()) {
        return load_from(&p);
    }
    legacy_path().map(|p| load_from(&p)).unwrap_or_default()
}

pub fn load_from(path: &Path) -> Prefs {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(prefs: &Prefs) {
    if let Some(p) = path() {
        save_to(&p, prefs);
    }
}

pub fn save_to(path: &Path, prefs: &Prefs) {
    if let Ok(text) = serde_json::to_string_pretty(prefs) {
        crate::prefs_tabs::write_private_file(path, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_legacy_prefs_with_defaults() {
        let prefs: Prefs = serde_json::from_str(r#"{"host":"gitlab.com","project":"g/p"}"#).unwrap();
        assert_eq!(prefs.host.as_deref(), Some("gitlab.com"));
        assert_eq!(prefs.project.as_deref(), Some("g/p"));
        assert_eq!(prefs.theme_mode, None);
        assert_eq!(prefs.theme_preference(), ThemePreference::Dark);
        assert!(prefs.is_dark());
        assert_eq!(prefs.spinner_style(), SpinnerStyle::Pajamas);
        assert_eq!(prefs.motion_mode(), MotionMode::System);
        assert!(!prefs.sidebar_collapsed);
        assert_eq!(prefs.ui_font_size(), 14);
        assert_eq!(prefs.mono_font_size(), DEFAULT_MONO_FONT_SIZE);
        assert_eq!(prefs.ui_font_family(), "GitLab Sans");
        assert_eq!(prefs.mono_font_family(), "GitLab Mono");
        assert_eq!(prefs.radius(), 8);
        assert_eq!(prefs.sidebar_width(), DEFAULT_SIDEBAR_WIDTH);
        assert_eq!(prefs.pipeline_graph_zoom(), DEFAULT_PIPELINE_GRAPH_ZOOM);
        assert!(prefs.realtime_updates());
    }

    #[test]
    fn parses_new_ui_motion_and_spinner_preferences() {
        let prefs: Prefs = serde_json::from_str(
            r#"{"theme_mode":"auto","spinner_style":"arc","motion_mode":"reduce","ui_font_size":16,"ui_font_family":".SystemUIFont","mono_font_family":"JetBrains Mono"}"#,
        )
        .unwrap();
        assert_eq!(prefs.theme_preference(), ThemePreference::Auto);
        assert_eq!(prefs.spinner_style(), SpinnerStyle::Arc);
        assert_eq!(prefs.motion_mode(), MotionMode::Reduce);
        assert_eq!(prefs.ui_font_size(), 16);
        assert_eq!(prefs.ui_font_family(), ".SystemUIFont");
        assert_eq!(prefs.mono_font_family(), "JetBrains Mono");
    }

    #[test]
    fn clamps_out_of_range_font_and_layout_values() {
        let mut p = Prefs {
            ui_font_size: Some(99),
            mono_font_size: Some(4),
            radius: Some(50),
            sidebar_width: Some(50),
            pipeline_graph_zoom: Some(250),
            realtime_updates: Some(false),
            ..Prefs::default()
        };
        assert_eq!(p.ui_font_size(), MAX_UI_FONT_SIZE);
        assert_eq!(p.mono_font_size(), MIN_MONO_FONT_SIZE);
        assert_eq!(p.radius(), 16);
        assert_eq!(p.sidebar_width(), 200);
        assert_eq!(p.pipeline_graph_zoom(), MAX_PIPELINE_GRAPH_ZOOM);
        p.pipeline_graph_zoom = Some(20);
        assert_eq!(p.pipeline_graph_zoom(), MIN_PIPELINE_GRAPH_ZOOM);
        p.reset_ui_defaults();
        assert_eq!(p.ui_font_size(), DEFAULT_UI_FONT_SIZE);
        assert_eq!(p.pipeline_graph_zoom(), DEFAULT_PIPELINE_GRAPH_ZOOM);
        assert_eq!(p.spinner_style(), SpinnerStyle::Pajamas);
        assert_eq!(p.motion_mode(), MotionMode::System);
        assert!(!p.realtime_updates());
    }
}
