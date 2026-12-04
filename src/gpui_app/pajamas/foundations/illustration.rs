//! Multi-color Pajamas illustrations (`GlIllustration`) pre-resolved for Light & Dark.
//!
//! Renders strictly via `gpui_kit::img()` with mode-prefixed embedded paths
//! (`pajamas/illustrations/light/<name>.svg` vs `.../dark/<name>.svg`) so GPUI's
//! path-keyed image cache switches Light/Dark instantaneously with zero runtime XML parsing.

use gpui_kit::{
    img, px, App, ImageSource, Img, ObjectFit, Pixels, Resource, SharedString, Styled as _,
    StyledImage as _,
};

use crate::gpui_app::assets::PAJAMAS_ILLUSTRATION_NAMES;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Pajamas standard illustration display sizes (`sm 72px / md 144px / lg 288px`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlIllustrationSize {
    Sm,
    #[default]
    Md,
    Lg,
    Custom(u16),
}

impl GlIllustrationSize {
    pub const fn raw_px(self) -> f32 {
        match self {
            Self::Sm => 72.0,
            Self::Md => 144.0,
            Self::Lg => 288.0,
            Self::Custom(n) => n as f32,
        }
    }

    pub fn px(self) -> Pixels {
        px(self.raw_px())
    }
}

/// Return all 253 sorted illustration names from `@gitlab/svgs@3.175.0`.
pub fn all_illustration_names() -> &'static [&'static str] {
    PAJAMAS_ILLUSTRATION_NAMES
}

/// Check whether `name` (relative path without `.svg`) is a compiled illustration.
pub fn has_illustration(name: &str) -> bool {
    PAJAMAS_ILLUSTRATION_NAMES.binary_search(&name).is_ok()
}

/// Return the Light or Dark pre-resolved embedded asset path for an illustration.
pub fn illustration_asset_path(name: &str, dark: bool) -> SharedString {
    let mode = if dark { "dark" } else { "light" };
    let clean = name.strip_suffix(".svg").unwrap_or(name);
    SharedString::from(format!("pajamas/illustrations/{mode}/{clean}.svg"))
}

/// Builder for multi-color Pajamas illustrations rendered via `gpui_kit::img()`.
#[derive(Debug, Clone)]
pub struct GlIllustration {
    name: SharedString,
    size: GlIllustrationSize,
}

impl GlIllustration {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self { name: name.into(), size: GlIllustrationSize::Md }
    }

    pub fn size(mut self, size: GlIllustrationSize) -> Self {
        self.size = size;
        self
    }

    pub fn asset_path(&self, dark: bool) -> SharedString {
        illustration_asset_path(self.name.as_ref(), dark)
    }

    /// Build a multi-color GPUI `Img` element bound to `cx.theme().is_dark()`.
    pub fn build(self, cx: &App) -> Img {
        self.build_for_mode(cx.pajamas_is_dark())
    }

    /// Build a multi-color GPUI `Img` element for an explicit Light/Dark mode.
    pub fn build_for_mode(self, dark: bool) -> Img {
        let size = self.size.px();
        img(ImageSource::Resource(Resource::Embedded(self.asset_path(dark))))
            .size(size)
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain)
    }
}
