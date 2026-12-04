//! Monochrome Pajamas iconography (`GlIcon`) backed by all 511 `@gitlab/svgs` `sprite_icons`.
//!
//! Strictly reserves GPUI `svg()` for monochrome `sprite_icons` tinted via `text_color`.
//! Multi-color illustrations, file icons, and logos use `img()` in sibling modules.

use gpui_kit::{px, svg, App, Hsla, IntoElement, Pixels, SharedString, Styled as _, Svg};

use crate::gpui_app::assets::PAJAMAS_ICON_NAMES;
use crate::gpui_app::pajamas::tokens::{ActivePajamasTokens as _, PajamasTokens};

/// Official Pajamas icon sizes (`8px..=72px`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlIconSize {
    Px8,
    Px12,
    Px14,
    #[default]
    Px16,
    Px24,
    Px32,
    Px48,
    Px72,
}

impl GlIconSize {
    pub const fn raw_px(self) -> f32 {
        match self {
            Self::Px8 => 8.0,
            Self::Px12 => 12.0,
            Self::Px14 => 14.0,
            Self::Px16 => 16.0,
            Self::Px24 => 24.0,
            Self::Px32 => 32.0,
            Self::Px48 => 48.0,
            Self::Px72 => 72.0,
        }
    }

    pub fn px(self) -> Pixels {
        px(self.raw_px())
    }
}

/// Semantic icon tint variants mapped directly to compiled `icon.color.*` tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlIconVariant {
    #[default]
    Default,
    Strong,
    Subtle,
    Disabled,
    Info,
    Success,
    Warning,
    Danger,
    Custom(u32),
}

impl GlIconVariant {
    pub fn color(self, dark: bool) -> Hsla {
        let t = PajamasTokens::for_mode(dark);
        match self {
            Self::Default => t.icon_default.hsla(),
            Self::Strong => t.icon_strong.hsla(),
            Self::Subtle => t.icon_subtle.hsla(),
            Self::Disabled => t.icon_disabled.hsla(),
            Self::Info => t.icon_info.hsla(),
            Self::Success => t.icon_success.hsla(),
            Self::Warning => t.icon_warning.hsla(),
            Self::Danger => t.icon_danger.hsla(),
            Self::Custom(hex) => gpui_kit::rgb(hex).into(),
        }
    }
}

/// Return all 511 sorted monochrome sprite icon names from `@gitlab/svgs@3.175.0`.
pub fn all_icon_names() -> &'static [&'static str] {
    PAJAMAS_ICON_NAMES
}

/// Check whether `name` is a valid compiled Pajamas sprite icon.
pub fn has_icon(name: &str) -> bool {
    PAJAMAS_ICON_NAMES.binary_search(&name).is_ok()
}

/// Return the embedded `GlabAssets` path for a monochrome Pajamas sprite icon.
pub fn icon_asset_path(name: &str) -> SharedString {
    SharedString::from(format!("pajamas/icons/{name}.svg"))
}

/// Builder for monochrome Pajamas sprite icons rendered via `gpui_kit::svg()`.
#[derive(Debug, Clone)]
pub struct GlIcon {
    name: SharedString,
    size: GlIconSize,
    variant: GlIconVariant,
    color_override: Option<Hsla>,
}

impl GlIcon {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            size: GlIconSize::Px16,
            variant: GlIconVariant::Default,
            color_override: None,
        }
    }

    pub fn size(mut self, size: GlIconSize) -> Self {
        self.size = size;
        self
    }

    pub fn variant(mut self, variant: GlIconVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color_override = Some(color);
        self
    }

    pub fn asset_path(&self) -> SharedString {
        icon_asset_path(self.name.as_ref())
    }

    /// Build a tinted GPUI `Svg` element bound to the active `App` theme mode.
    pub fn build(self, cx: &App) -> Svg {
        let color = self
            .color_override
            .unwrap_or_else(|| self.variant.color(cx.pajamas_is_dark()));
        svg()
            .path(self.asset_path())
            .size(self.size.px())
            .flex_shrink_0()
            .text_color(color)
    }

    /// Convenience helper when the caller already knows `dark`.
    pub fn into_svg(self, dark: bool) -> impl IntoElement {
        let color = self
            .color_override
            .unwrap_or_else(|| self.variant.color(dark));
        svg()
            .path(self.asset_path())
            .size(self.size.px())
            .flex_shrink_0()
            .text_color(color)
    }
}
