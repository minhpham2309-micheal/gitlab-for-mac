use std::time::Duration;

use gpui_kit::{
    base::{motion::Easing, set_reduce_motion_preference, ReduceMotionPreference},
    component::{Theme, ThemeColor, ThemeMode},
    px, App, Hsla, WindowAppearance,
};

use crate::gpui_app::pajamas::tokens::PajamasTokens;
use crate::gpui_app::pajamas_theme_colors::build_theme_colors;
use crate::prefs::{MotionMode, Prefs, ThemePreference};

pub const TANUKI_HEX: u32 = 0xFC6D26;
/// Exact GitLab Studio `.panels-container` border-radius (`0.75rem` = `12px`).
pub const STUDIO_PANEL_RADIUS: f32 = 12.0;

#[derive(Debug, Clone, Copy)]
pub struct StatusBadgePalette {
    pub bg: Hsla,
    pub icon: Hsla,
    pub text: Hsla,
}

pub fn tanuki_color() -> Hsla {
    PajamasTokens::DARK.brand_tanuki.hsla()
}

pub fn studio_shell_bg(dark: bool) -> Hsla {
    PajamasTokens::for_mode(dark).chrome_bg.hsla()
}

pub fn studio_panel_border(dark: bool) -> Hsla {
    PajamasTokens::for_mode(dark).border_default.hsla()
}

/// Resolve whether the active palette should be Dark from `Prefs` + optional macOS `WindowAppearance`.
pub fn resolve_theme_is_dark(prefs: &Prefs, appearance: Option<WindowAppearance>) -> bool {
    match prefs.theme_preference() {
        ThemePreference::Light => false,
        ThemePreference::Dark => true,
        ThemePreference::Auto => matches!(
            appearance,
            None | Some(WindowAppearance::Dark | WindowAppearance::VibrantDark)
        ),
    }
}

pub fn apply_theme_from_prefs(prefs: &Prefs, cx: &mut App) {
    apply_theme_with_appearance(prefs, None, cx);
}

pub fn apply_theme_for_window(prefs: &Prefs, appearance: WindowAppearance, cx: &mut App) {
    apply_theme_with_appearance(prefs, Some(appearance), cx);
}

/// Switch the live GPUI Pajamas theme palette without mutating persisted `prefs.json`.
pub fn preview_pajamas_mode(dark: bool, cx: &mut App) {
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    let palette = build_theme_colors(dark);
    Theme::update(cx, |theme| theme.colors = palette);
    cx.refresh_windows();
}

fn apply_theme_with_appearance(prefs: &Prefs, appearance: Option<WindowAppearance>, cx: &mut App) {
    let dark = resolve_theme_is_dark(prefs, appearance);
    let mode = if dark { ThemeMode::Dark } else { ThemeMode::Light };
    Theme::change(mode, None, cx);
    let palette = build_theme_colors(dark);
    let ui_font = prefs.ui_font_family().to_string();
    let ui_size = prefs.ui_font_size() as f32;
    let mono_font = prefs.mono_font_family().to_string();
    let mono_size = prefs.mono_font_size() as f32;
    let radius = prefs.radius() as f32;
    let out_cubic = Easing::cubic_bezier(0.22, 0.61, 0.36, 1.0).expect("valid OutCubic");
    Theme::update(cx, |theme| {
        theme.colors = palette;
        theme.font_family = ui_font.into();
        theme.font_size = px(ui_size);
        theme.mono_font_family = mono_font.into();
        theme.mono_font_size = px(mono_size);
        theme.radius = px(radius);
        theme.radius_lg = px((radius + 4.).min(16.));
        theme.motion.duration_fast = Duration::from_millis(100);
        theme.motion.duration_normal = Duration::from_millis(200);
        theme.motion.duration_slow = Duration::from_millis(400);
        theme.motion.easing_enter = out_cubic.clone();
        theme.motion.easing_exit = out_cubic.clone();
        theme.motion.easing_move = out_cubic;
    });
    let motion_pref = match prefs.motion_mode() {
        MotionMode::System => ReduceMotionPreference::System,
        MotionMode::Reduce => ReduceMotionPreference::Reduce,
        MotionMode::Allow => ReduceMotionPreference::Allow,
    };
    set_reduce_motion_preference(motion_pref, cx);
    cx.refresh_windows();
}

pub fn pajamas_dark() -> ThemeColor {
    build_theme_colors(true)
}

pub fn pajamas_light() -> ThemeColor {
    build_theme_colors(false)
}

pub fn status_badge_palette(status: &str, dark: bool) -> StatusBadgePalette {
    let t = PajamasTokens::for_mode(dark);
    let (bg, icon, text) = match status {
        "success" | "passed" | "opened" | "open" | "active" | "online" => {
            (t.status_success_bg, t.status_success_icon, t.status_success_text)
        }
        "merged" | "running" | "waiting_for_resource" | "preparing" | "waiting_for_callback" | "canceling" => {
            (t.status_info_bg, t.status_info_icon, t.status_info_text)
        }
        "failed" | "closed" => (t.status_danger_bg, t.status_danger_icon, t.status_danger_text),
        "pending" | "manual" | "locked" | "warning" => {
            (t.status_warning_bg, t.status_warning_icon, t.status_warning_text)
        }
        // `created` and all unknown/skipped/canceled states use neutral status tokens.
        _ => (t.status_neutral_bg, t.status_neutral_icon, t.status_neutral_text),
    };
    StatusBadgePalette { bg: bg.hsla(), icon: icon.hsla(), text: text.hsla() }
}

pub fn status_color(status: &str, dark: bool) -> Hsla { status_badge_palette(status, dark).icon }

pub fn status_icon_path(status: &str) -> &'static str {
    match status {
        "success" | "passed" | "merged" => "icons/glab-status-success.svg",
        "failed" => "icons/glab-status-failed.svg",
        "running" | "preparing" | "canceling" => "icons/glab-status-running.svg",
        "canceled" | "cancelled" => "icons/glab-status-canceled.svg",
        "manual" => "icons/glab-status-manual.svg",
        "pending" | "created" | "waiting_for_resource" | "waiting_for_callback" => "icons/glab-status-pending.svg",
        _ => "icons/glab-status-skipped.svg",
    }
}
