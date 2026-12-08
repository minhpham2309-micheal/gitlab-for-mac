//! WCAG 2.1 sRGB relative luminance & contrast ratio evaluator auditing compiled
//! Light and Dark [`PajamasTokens`] semantic pairs against AA / AAA thresholds.

use crate::gpui_app::pajamas::tokens::{require_token_rgba, token_keys as k, PajamasTokens, Rgba8};

/// WCAG 2.1 contrast conformance threshold levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WcagLevel {
    /// AA normal text (`>= 4.5:1`).
    AaNormal,
    /// AA large text (>= 18pt / 14pt bold) and non-text UI components / focus rings (`>= 3.0:1`).
    AaLargeOrUi,
    /// AAA enhanced normal text (`>= 7.0:1`).
    AaaNormal,
}

impl WcagLevel {
    pub const fn min_ratio(self) -> f64 {
        match self {
            Self::AaNormal => 4.5,
            Self::AaLargeOrUi => 3.0,
            Self::AaaNormal => 7.0,
        }
    }

    pub fn meets(self, ratio: f64) -> bool {
        ratio + 1e-6 >= self.min_ratio()
    }
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// Alpha-composite `fg` over opaque background `bg` in sRGB before luminance calculation.
pub fn composite_over(fg: Rgba8, bg: Rgba8) -> Rgba8 {
    if fg.a == 255 { return fg; }
    let a = fg.a as f64 / 255.0;
    let inv = 1.0 - a;
    let mix = |f: u8, b: u8| ((f as f64 * a + b as f64 * inv).round()).clamp(0.0, 255.0) as u8;
    Rgba8::new(mix(fg.r, bg.r), mix(fg.g, bg.g), mix(fg.b, bg.b), 255)
}

/// WCAG 2.1 relative luminance `L` in `0.0..=1.0`.
pub fn relative_luminance(color: Rgba8) -> f64 {
    0.2126 * srgb_channel_to_linear(color.r)
        + 0.7152 * srgb_channel_to_linear(color.g)
        + 0.0722 * srgb_channel_to_linear(color.b)
}

/// WCAG 2.1 contrast ratio `(L1 + 0.05) / (L2 + 0.05)` in `1.0..=21.0`.
pub fn wcag_contrast_ratio(fg: Rgba8, bg: Rgba8) -> f64 {
    let fg_flat = composite_over(fg, bg);
    let l1 = relative_luminance(fg_flat);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Single audited semantic foreground/background pair from [`PajamasTokens`].
#[derive(Debug, Clone)]
pub struct ContrastAuditRow {
    pub name: &'static str,
    pub fg: Rgba8,
    pub bg: Rgba8,
    pub required: WcagLevel,
    pub ratio: f64,
    pub passed: bool,
}

impl ContrastAuditRow {
    fn check(name: &'static str, fg: Rgba8, bg: Rgba8, required: WcagLevel) -> Self {
        let ratio = wcag_contrast_ratio(fg, bg);
        Self { name, fg, bg, required, ratio, passed: required.meets(ratio) }
    }
}

/// Audit core Pajamas semantic text, status, button, link, tooltip, token, label, broadcast, and focus-ring pairs.
pub fn audit_pajamas_tokens(dark: bool) -> Vec<ContrastAuditRow> {
    let t = PajamasTokens::for_mode(dark);
    let tk = |key: &str| require_token_rgba(key, dark);
    let link_hover = tk(if dark { k::COLOR_BLUE_100 } else { k::COLOR_BLUE_800 });
    let link_active = tk(if dark { k::COLOR_BLUE_100 } else { k::COLOR_BLUE_900 });
    let mut rows = vec![
        ContrastAuditRow::check("text.default on bg.default", t.text_default, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("text.strong on bg.default", t.text_strong, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("text.heading on bg.default", t.text_heading, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("text.subtle on bg.default", t.text_subtle, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("text.default on bg.subtle", t.text_default, t.bg_subtle, WcagLevel::AaNormal),
        ContrastAuditRow::check("text.link on bg.default", t.text_link, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("link.hover on bg.default", link_hover, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("link.active on bg.default", link_active, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("text.success on bg.default", t.text_success, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("text.warning on bg.default", t.text_warning, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("text.danger on bg.default", t.text_danger, t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("btn.confirm fg on bg", t.btn_confirm_fg, t.btn_confirm_bg, WcagLevel::AaNormal),
        ContrastAuditRow::check("btn.danger fg on bg", t.btn_danger_fg, t.btn_danger_bg, WcagLevel::AaNormal),
        ContrastAuditRow::check("status.success text on bg", t.status_success_text, t.status_success_bg, WcagLevel::AaNormal),
        ContrastAuditRow::check("status.info text on bg", t.status_info_text, t.status_info_bg, WcagLevel::AaNormal),
        ContrastAuditRow::check("status.warning text on bg", t.status_warning_text, t.status_warning_bg, WcagLevel::AaNormal),
        ContrastAuditRow::check("status.danger text on bg", t.status_danger_text, t.status_danger_bg, WcagLevel::AaNormal),
        ContrastAuditRow::check("status.neutral text on bg", t.status_neutral_text, t.status_neutral_bg, WcagLevel::AaNormal),
        ContrastAuditRow::check("status.brand text on bg", t.status_brand_text, t.status_brand_bg, WcagLevel::AaNormal),
        ContrastAuditRow::check("status.success icon on bg.default", t.status_success_icon, t.bg_default, WcagLevel::AaLargeOrUi),
        ContrastAuditRow::check("status.info icon on bg.default", t.status_info_icon, t.bg_default, WcagLevel::AaLargeOrUi),
        ContrastAuditRow::check("status.warning icon on bg.default", t.status_warning_icon, t.bg_default, WcagLevel::AaLargeOrUi),
        ContrastAuditRow::check("status.danger icon on bg.default", t.status_danger_icon, t.bg_default, WcagLevel::AaLargeOrUi),
        ContrastAuditRow::check("status.neutral icon on bg.default", t.status_neutral_icon, t.bg_default, WcagLevel::AaLargeOrUi),
        ContrastAuditRow::check("status.brand icon on bg.default", t.status_brand_icon, t.bg_default, WcagLevel::AaLargeOrUi),
        ContrastAuditRow::check("nav.item.hover fg on bg", tk(k::NAV_ITEM_FOREGROUND_COLOR_HOVER), tk(k::NAV_ITEM_BACKGROUND_COLOR_HOVER), WcagLevel::AaNormal),
        ContrastAuditRow::check("tooltip feedback.strong text on bg", tk(k::FEEDBACK_STRONG_TEXT_COLOR), tk(k::FEEDBACK_STRONG_BACKGROUND_COLOR), WcagLevel::AaNormal),
        ContrastAuditRow::check("token fg on bg", tk(k::TOKEN_FOREGROUND_COLOR), tk(k::TOKEN_BACKGROUND_COLOR), WcagLevel::AaNormal),
        ContrastAuditRow::check("token.search-type fg on bg", tk(k::TOKEN_FOREGROUND_COLOR), tk(k::FILTERED_SEARCH_TOKEN_TYPE_BACKGROUND_COLOR_DEFAULT), WcagLevel::AaNormal),
        ContrastAuditRow::check("token.search-value fg on bg", tk(k::TOKEN_FOREGROUND_COLOR), tk(k::FILTERED_SEARCH_TOKEN_DATA_BACKGROUND_COLOR_DEFAULT), WcagLevel::AaNormal),
        ContrastAuditRow::check("label.scoped text on bg.default", tk(k::LABEL_SCOPED_TEXT_COLOR), t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("label.scoped close icon on bg.default", tk(k::LABEL_SCOPED_BUTTON_ICON_COLOR_DEFAULT), t.bg_default, WcagLevel::AaNormal),
        ContrastAuditRow::check("label.light text on neutral.0", tk(k::LABEL_LIGHT_TEXT_COLOR), tk(k::COLOR_NEUTRAL_0), WcagLevel::AaNormal),
        ContrastAuditRow::check("label.dark text on neutral.950", tk(k::LABEL_DARK_TEXT_COLOR), tk(k::COLOR_NEUTRAL_950), WcagLevel::AaNormal),
        ContrastAuditRow::check("focus.ring.outer on bg.default", t.focus_ring_outer, t.bg_default, WcagLevel::AaLargeOrUi),
        ContrastAuditRow::check("control.border.error on bg.default", t.control_border_error, t.bg_default, WcagLevel::AaLargeOrUi),
    ];
    for (name, fg_k, bg_k) in [
        ("broadcast.indigo icon on bg", k::BROADCAST_BANNER_ICON_COLOR_INDIGO, k::BROADCAST_BANNER_BACKGROUND_COLOR_INDIGO),
        ("broadcast.lightindigo icon on bg", k::BROADCAST_BANNER_ICON_COLOR_LIGHTINDIGO, k::BROADCAST_BANNER_BACKGROUND_COLOR_LIGHTINDIGO),
        ("broadcast.blue icon on bg", k::BROADCAST_BANNER_ICON_COLOR_BLUE, k::BROADCAST_BANNER_BACKGROUND_COLOR_BLUE),
        ("broadcast.lightblue icon on bg", k::BROADCAST_BANNER_ICON_COLOR_LIGHTBLUE, k::BROADCAST_BANNER_BACKGROUND_COLOR_LIGHTBLUE),
        ("broadcast.green icon on bg", k::BROADCAST_BANNER_ICON_COLOR_GREEN, k::BROADCAST_BANNER_BACKGROUND_COLOR_GREEN),
        ("broadcast.lightgreen icon on bg", k::BROADCAST_BANNER_ICON_COLOR_LIGHTGREEN, k::BROADCAST_BANNER_BACKGROUND_COLOR_LIGHTGREEN),
        ("broadcast.red icon on bg", k::BROADCAST_BANNER_ICON_COLOR_RED, k::BROADCAST_BANNER_BACKGROUND_COLOR_RED),
        ("broadcast.lightred icon on bg", k::BROADCAST_BANNER_ICON_COLOR_LIGHTRED, k::BROADCAST_BANNER_BACKGROUND_COLOR_LIGHTRED),
        ("broadcast.dark icon on bg", k::BROADCAST_BANNER_ICON_COLOR_DARK, k::BROADCAST_BANNER_BACKGROUND_COLOR_DARK),
        ("broadcast.light icon on bg", k::BROADCAST_BANNER_ICON_COLOR_LIGHT, k::BROADCAST_BANNER_BACKGROUND_COLOR_LIGHT),
    ] {
        rows.push(ContrastAuditRow::check(name, tk(fg_k), tk(bg_k), WcagLevel::AaNormal));
    }
    rows
}
