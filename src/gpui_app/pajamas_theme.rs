use std::time::Duration;

use gpui_kit::{
    base::{motion::Easing, set_reduce_motion_preference, ReduceMotionPreference},
    component::{Theme, ThemeColor, ThemeMode},
    px, App, Hsla, WindowAppearance,
};

use crate::gpui_app::pajamas::tokens::{token_color, PajamasTokens};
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
    let palette = if dark { pajamas_dark() } else { pajamas_light() };
    Theme::update(cx, |theme| theme.colors = palette);
    cx.refresh_windows();
}

fn apply_theme_with_appearance(prefs: &Prefs, appearance: Option<WindowAppearance>, cx: &mut App) {
    let dark = resolve_theme_is_dark(prefs, appearance);
    let mode = if dark { ThemeMode::Dark } else { ThemeMode::Light };
    Theme::change(mode, None, cx);
    let palette = if dark { pajamas_dark() } else { pajamas_light() };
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
        theme.radius_lg = px((radius + 4.).min(18.));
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

fn tok(key: &str, dark: bool) -> Hsla {
    token_color(key, dark).unwrap_or_else(|| PajamasTokens::for_mode(dark).bg_default.hsla())
}

fn build_theme_colors(dark: bool) -> ThemeColor {
    let t = PajamasTokens::for_mode(dark);
    let mut c = if dark { *ThemeColor::dark() } else { *ThemeColor::light() };
    c.background = t.bg_default.hsla();
    c.foreground = t.text_default.hsla();
    c.sidebar = t.chrome_bg.hsla();
    c.sidebar_foreground = t.text_default.hsla();
    c.sidebar_border = t.border_subtle.hsla();
    c.sidebar_accent = t.bg_subtle.hsla();
    c.sidebar_accent_foreground = t.text_strong.hsla();
    c.sidebar_primary = t.btn_confirm_bg.hsla();
    c.sidebar_primary_foreground = t.btn_confirm_fg.hsla();
    c.title_bar = t.chrome_bg.hsla();
    c.title_bar_border = t.chrome_bg.hsla();
    c.status_bar = t.chrome_bg.hsla();
    c.status_bar_border = t.border_subtle.hsla();
    c.border = t.border_default.hsla();
    c.input = t.control_border.hsla();
    c.popover = t.bg_overlap.hsla();
    c.popover_foreground = t.text_default.hsla();
    c.secondary = t.bg_subtle.hsla();
    c.secondary_hover = t.bg_strong.hsla();
    c.secondary_active = t.border_default.hsla();
    c.secondary_foreground = t.text_default.hsla();
    c.accent = t.bg_strong.hsla();
    c.accent_foreground = t.text_strong.hsla();
    c.muted = t.bg_subtle.hsla();
    c.muted_foreground = t.text_subtle.hsla();
    c.list = t.bg_default.hsla();
    c.list_head = t.bg_subtle.hsla();
    c.list_hover = if dark { tok("color.neutral.900", true) } else { tok("color.neutral.10", false) };
    c.list_active = if dark { tok("color.neutral.800", true) } else { tok("feedback.info.background.color", false) };
    c.list_active_border = t.focus_ring_outer.hsla();
    c.primary = t.btn_confirm_bg.hsla();
    c.primary_hover = t.btn_confirm_hover.hsla();
    c.primary_active = t.btn_confirm_active.hsla();
    c.primary_foreground = t.btn_confirm_fg.hsla();
    c.button_primary = c.primary;
    c.button_primary_hover = c.primary_hover;
    c.button_primary_active = c.primary_active;
    c.button_primary_foreground = c.primary_foreground;
    c.link = t.text_link.hsla();
    c.link_hover = tok("color.blue.300", dark);
    c.link_active = tok("color.blue.500", dark);
    c.ring = t.focus_ring_outer.hsla();
    c.caret = t.brand_tanuki.hsla();
    c.success = t.status_success_icon.hsla();
    c.success_foreground = t.btn_confirm_fg.hsla();
    c.warning = t.status_warning_icon.hsla();
    c.warning_foreground = t.btn_confirm_fg.hsla();
    c.danger = t.btn_danger_bg.hsla();
    c.danger_hover = t.btn_danger_hover.hsla();
    c.danger_foreground = t.btn_danger_fg.hsla();
    c.button_danger = c.danger;
    c.button_danger_hover = c.danger_hover;
    c.button_danger_foreground = c.danger_foreground;
    c.info = t.status_info_icon.hsla();
    c.info_foreground = t.btn_confirm_fg.hsla();
    c.tab_bar = t.bg_default.hsla();
    c.tab_active = t.bg_subtle.hsla();
    c.tab_active_foreground = t.text_strong.hsla();
    c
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
        "success" | "passed" | "opened" | "open" | "active" | "online" => (t.status_success_bg, t.status_success_icon, t.status_success_text),
        "merged" | "running" | "pending" | "created" | "waiting_for_resource" | "preparing" | "waiting_for_callback" | "canceling" => (t.status_info_bg, t.status_info_icon, t.status_info_text),
        "failed" | "closed" => (t.status_danger_bg, t.status_danger_icon, t.status_danger_text),
        "manual" | "locked" | "warning" => (t.status_warning_bg, t.status_warning_icon, t.status_warning_text),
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
