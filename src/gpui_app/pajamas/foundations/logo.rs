//! GitLab Brand Logo, Logomark, clearspace rules, and 124 `@gitlab/svgs` logos.
//!
//! Renders multi-color Tanuki / third-party logos via `gpui_kit::img()` and
//! monochrome logomarks via `gpui_kit::svg()`.

use gpui_kit::{
    div, img, px, svg, AnyElement, App, Hsla, ImageSource, IntoElement as _, ObjectFit,
    ParentElement as _, Pixels, Resource, SharedString, Styled as _, StyledImage as _,
};

use crate::gpui_app::assets::PAJAMAS_LOGO_ENTRIES;
use crate::gpui_app::pajamas::foundations::illustration::illustration_asset_path;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Visual variant for [`GlLogo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlLogoVariant {
    /// Official full-color Tanuki mark rendered via `img()`.
    #[default]
    FullColor,
    /// Monochrome Tanuki logomark rendered via `svg()` and tinted by token/override.
    Monochrome,
}

/// Return all 124 compiled `(short_name, illustration_rel_path)` logo entries.
pub fn all_logo_entries() -> &'static [(&'static str, &'static str)] {
    PAJAMAS_LOGO_ENTRIES
}

/// Look up an official `@gitlab/svgs` logo path by short name (e.g. `"gitlab_logo"` or `"rust"`).
pub fn resolve_logo_rel(name: &str) -> Option<&'static str> {
    let clean = name.strip_suffix(".svg").unwrap_or(name);
    PAJAMAS_LOGO_ENTRIES
        .iter()
        .find(|(short, rel)| *short == clean || *rel == clean)
        .map(|(_, rel)| *rel)
}

/// Builder for GitLab core logos, logomarks, and ecosystem logos with brand clearspace.
#[derive(Debug, Clone)]
pub struct GlLogo {
    logo_rel: SharedString,
    variant: GlLogoVariant,
    size_px: f32,
    apply_clearspace: bool,
    mono_color: Option<Hsla>,
}

impl GlLogo {
    /// Core GitLab Tanuki logo (`gitlab_logo`).
    pub fn gitlab() -> Self {
        Self {
            logo_rel: SharedString::from("gitlab_logo"),
            variant: GlLogoVariant::FullColor,
            size_px: 24.0,
            apply_clearspace: false,
            mono_color: None,
        }
    }

    /// Any of the 124 logos from `@gitlab/svgs/dist/logos.json`.
    pub fn named(name: &str) -> Self {
        let rel = resolve_logo_rel(name).unwrap_or("gitlab_logo");
        Self {
            logo_rel: SharedString::from(rel),
            variant: GlLogoVariant::FullColor,
            size_px: 24.0,
            apply_clearspace: false,
            mono_color: None,
        }
    }

    pub fn variant(mut self, variant: GlLogoVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size_px: f32) -> Self {
        self.size_px = size_px;
        self
    }

    /// Apply GitLab Brand minimum clearspace (`0.25x` logo size on all sides).
    pub fn with_clearspace(mut self) -> Self {
        self.apply_clearspace = true;
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.mono_color = Some(color);
        self
    }

    /// Minimum brand clearspace in pixels (`0.25 * size`).
    pub fn clearspace_px(&self) -> Pixels {
        px((self.size_px * 0.25).ceil())
    }

    pub fn build(self, cx: &App) -> AnyElement {
        self.build_for_mode(cx.pajamas_is_dark())
    }

    pub fn build_for_mode(self, dark: bool) -> AnyElement {
        let pad = if self.apply_clearspace { self.clearspace_px() } else { px(0.0) };
        let size = px(self.size_px);
        let inner: AnyElement = match self.variant {
            GlLogoVariant::FullColor => {
                let path = if self.logo_rel.ends_with(".png") {
                    SharedString::from(format!("pajamas/logos/{}", self.logo_rel))
                } else {
                    illustration_asset_path(self.logo_rel.as_ref(), dark)
                };
                img(ImageSource::Resource(Resource::Embedded(path)))
                    .size(size)
                    .flex_shrink_0()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element()
            }
            GlLogoVariant::Monochrome => {
                let color = self.mono_color.unwrap_or_else(|| {
                    crate::gpui_app::pajamas::tokens::PajamasTokens::for_mode(dark)
                        .icon_default
                        .hsla()
                });
                svg()
                    .path("pajamas/icons/tanuki.svg")
                    .size(size)
                    .flex_shrink_0()
                    .text_color(color)
                    .into_any_element()
            }
        };

        if self.apply_clearspace {
            div().p(pad).flex().items_center().justify_center().child(inner).into_any_element()
        } else {
            inner
        }
    }
}
