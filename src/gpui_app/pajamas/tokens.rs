//! Build-time compiled GitLab Pajamas DTCG design tokens (Light & Dark).
//!
//! `ActivePajamasTokens` derives directly from `cx.theme().is_dark()` so there
//! is never a separate global theme flag that can drift from `Theme::change`.

use gpui_kit::{component::ActiveTheme as _, rgba, App, Hsla};

/// Compact sRGB + alpha representation compiled from Pajamas token JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba8 {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn to_u32(self) -> u32 {
        ((self.r as u32) << 24)
            | ((self.g as u32) << 16)
            | ((self.b as u32) << 8)
            | (self.a as u32)
    }

    pub fn hsla(self) -> Hsla {
        rgba(self.to_u32()).into()
    }
}

/// DTCG token category for entries in [`ALL_TOKENS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    Color,
    Dimension,
    FontFamily,
    FontWeight,
    Typography,
    Number,
    Shadow,
    String,
}

/// One compiled Light/Dark leaf entry from `@gitlab/ui` `tokens.json`.
#[derive(Debug, Clone, Copy)]
pub struct RawTokenEntry {
    pub key: &'static str,
    pub kind: TokenKind,
    pub light_raw: &'static str,
    pub dark_raw: &'static str,
    pub light_rgba: Option<Rgba8>,
    pub dark_rgba: Option<Rgba8>,
    pub light_px: Option<f32>,
    pub dark_px: Option<f32>,
}

impl RawTokenEntry {
    pub fn raw(&self, dark: bool) -> &'static str {
        if dark { self.dark_raw } else { self.light_raw }
    }

    pub fn color(&self, dark: bool) -> Option<Hsla> {
        let c = if dark { self.dark_rgba } else { self.light_rgba };
        c.map(Rgba8::hsla)
    }

    pub fn px_value(&self, dark: bool) -> Option<f32> {
        if dark { self.dark_px } else { self.light_px }
    }
}

/// Single drop-shadow layer compiled from Pajamas `shadow.*` tokens.
#[derive(Debug, Clone, Copy)]
pub struct ShadowLayer {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba8,
}

/// Strongly typed core Pajamas semantic and contextual palette.
#[derive(Debug, Clone, Copy)]
pub struct PajamasTokens {
    pub bg_default: Rgba8,
    pub bg_subtle: Rgba8,
    pub bg_strong: Rgba8,
    pub bg_section: Rgba8,
    pub bg_overlap: Rgba8,
    pub bg_overlay: Rgba8,
    pub bg_disabled: Rgba8,
    pub chrome_bg: Rgba8,
    pub text_default: Rgba8,
    pub text_strong: Rgba8,
    pub text_subtle: Rgba8,
    pub text_heading: Rgba8,
    pub text_disabled: Rgba8,
    pub text_link: Rgba8,
    pub text_success: Rgba8,
    pub text_warning: Rgba8,
    pub text_danger: Rgba8,
    pub border_default: Rgba8,
    pub border_strong: Rgba8,
    pub border_subtle: Rgba8,
    pub border_section: Rgba8,
    pub icon_default: Rgba8,
    pub icon_strong: Rgba8,
    pub icon_subtle: Rgba8,
    pub icon_disabled: Rgba8,
    pub icon_info: Rgba8,
    pub icon_success: Rgba8,
    pub icon_warning: Rgba8,
    pub icon_danger: Rgba8,
    pub control_border: Rgba8,
    pub control_border_error: Rgba8,
    pub focus_ring_outer: Rgba8,
    pub focus_ring_inner: Rgba8,
    pub brand_tanuki: Rgba8,
    pub btn_confirm_bg: Rgba8,
    pub btn_confirm_hover: Rgba8,
    pub btn_confirm_active: Rgba8,
    pub btn_confirm_fg: Rgba8,
    pub btn_danger_bg: Rgba8,
    pub btn_danger_hover: Rgba8,
    pub btn_danger_fg: Rgba8,
    pub status_success_bg: Rgba8,
    pub status_success_icon: Rgba8,
    pub status_success_text: Rgba8,
    pub status_info_bg: Rgba8,
    pub status_info_icon: Rgba8,
    pub status_info_text: Rgba8,
    pub status_danger_bg: Rgba8,
    pub status_danger_icon: Rgba8,
    pub status_danger_text: Rgba8,
    pub status_warning_bg: Rgba8,
    pub status_warning_icon: Rgba8,
    pub status_warning_text: Rgba8,
    pub status_neutral_bg: Rgba8,
    pub status_neutral_icon: Rgba8,
    pub status_neutral_text: Rgba8,
    pub status_brand_bg: Rgba8,
    pub status_brand_icon: Rgba8,
    pub status_brand_text: Rgba8,
    pub tab_indicator: Rgba8,
}

include!(concat!(env!("OUT_DIR"), "/pajamas_tokens.rs"));

impl PajamasTokens {
    pub const LIGHT: Self = PAJAMAS_LIGHT;
    pub const DARK: Self = PAJAMAS_DARK;

    pub const fn for_mode(dark: bool) -> &'static Self {
        if dark { &Self::DARK } else { &Self::LIGHT }
    }
}

/// Binary-search any of the 1,120 compiled Light/Dark tokens by dotted key.
pub fn lookup_token(key: &str) -> Option<&'static RawTokenEntry> {
    ALL_TOKENS.binary_search_by_key(&key, |entry| entry.key).ok().map(|idx| &ALL_TOKENS[idx])
}

/// Resolve any compiled Pajamas color token as [`Rgba8`] for Light or Dark mode.
pub fn token_rgba(key: &str, dark: bool) -> Option<Rgba8> {
    lookup_token(key).and_then(|entry| if dark { entry.dark_rgba } else { entry.light_rgba })
}

/// Resolve a compile-time-verified Pajamas color token as [`Rgba8`] (panics if absent).
pub fn require_token_rgba(key: &str, dark: bool) -> Rgba8 {
    token_rgba(key, dark).unwrap_or_else(|| panic!("missing Pajamas color token: {key}"))
}

/// Resolve any compiled Pajamas color token by dotted key for Light or Dark mode.
pub fn token_color(key: &str, dark: bool) -> Option<Hsla> {
    token_rgba(key, dark).map(Rgba8::hsla)
}

/// Resolve a compile-time-verified Pajamas color token as [`Hsla`] (panics if absent).
pub fn require_token_color(key: &str, dark: bool) -> Hsla {
    require_token_rgba(key, dark).hsla()
}

/// Zero-drift accessor bound directly to `cx.theme().is_dark()`.
pub trait ActivePajamasTokens {
    fn pajamas_is_dark(&self) -> bool;
    fn pajamas(&self) -> &'static PajamasTokens { PajamasTokens::for_mode(self.pajamas_is_dark()) }
    fn pajamas_color(&self, key: &str) -> Option<Hsla> { token_color(key, self.pajamas_is_dark()) }
}

impl ActivePajamasTokens for App {
    fn pajamas_is_dark(&self) -> bool { self.theme().is_dark() }
}
