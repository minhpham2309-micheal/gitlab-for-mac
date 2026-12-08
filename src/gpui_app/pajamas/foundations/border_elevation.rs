//! Pajamas border widths, concentric radii, elevation shadows, focus ring, and z-index layers.

use gpui_kit::{point, px, BoxShadow, Hsla, Pixels};

use crate::gpui_app::pajamas::tokens::{
    PajamasTokens, ShadowLayer, SHADOW_LG_DARK, SHADOW_LG_LIGHT, SHADOW_MD_DARK, SHADOW_MD_LIGHT,
    SHADOW_SM_DARK, SHADOW_SM_LIGHT, ZINDEX_LAYERS,
};

/// Pajamas border widths (`1 / 2 / 3 / 4 / 5 / 8px`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BorderWidth {
    W1,
    W2,
    W3,
    W4,
    W5,
    W8,
}

impl BorderWidth {
    pub const fn raw_px(self) -> f32 {
        match self {
            Self::W1 => 1.0,
            Self::W2 => 2.0,
            Self::W3 => 3.0,
            Self::W4 => 4.0,
            Self::W5 => 5.0,
            Self::W8 => 8.0,
        }
    }

    pub fn px(self) -> Pixels {
        px(self.raw_px())
    }
}

/// Pajamas border radius tokens (`none` through `full`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BorderRadius {
    None,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    Xl2,
    Xl3,
    Full,
}

impl BorderRadius {
    pub const fn raw_px(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Xs => 1.0,
            Self::Sm => 2.0,
            Self::Md => 4.0,
            Self::Lg => 8.0,
            Self::Xl => 12.0,
            Self::Xl2 => 16.0,
            Self::Xl3 => 24.0,
            Self::Full => 9999.0,
        }
    }

    pub fn px(self) -> Pixels {
        px(self.raw_px())
    }
}

/// Compute concentric inner border radius (`max(0, outer - padding)`).
pub fn concentric_inner_radius(outer: BorderRadius, padding_px: f32) -> Pixels {
    px((outer.raw_px() - padding_px).max(0.0))
}

/// Pajamas elevation shadow presets compiled from `shadow.{sm,md,lg}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShadowLevel {
    Sm,
    Md,
    Lg,
}

impl ShadowLevel {
    pub fn layers(self, dark: bool) -> &'static [ShadowLayer] {
        match (self, dark) {
            (Self::Sm, false) => SHADOW_SM_LIGHT,
            (Self::Sm, true) => SHADOW_SM_DARK,
            (Self::Md, false) => SHADOW_MD_LIGHT,
            (Self::Md, true) => SHADOW_MD_DARK,
            (Self::Lg, false) => SHADOW_LG_LIGHT,
            (Self::Lg, true) => SHADOW_LG_DARK,
        }
    }

    pub fn box_shadows(self, dark: bool) -> Vec<BoxShadow> {
        self.layers(dark)
            .iter()
            .map(|layer| BoxShadow {
                color: layer.color.hsla(),
                offset: point(px(layer.offset_x), px(layer.offset_y)),
                blur_radius: px(layer.blur),
                spread_radius: px(layer.spread),
                inset: false,
            })
            .collect()
    }
}

/// Pajamas 2px outer + 1px inner accessible focus ring shadows.
#[derive(Debug, Clone, Copy)]
pub struct FocusRing;

impl FocusRing {
    pub fn outer_color(dark: bool) -> Hsla {
        PajamasTokens::for_mode(dark).focus_ring_outer.hsla()
    }

    pub fn inner_color(dark: bool) -> Hsla {
        PajamasTokens::for_mode(dark).focus_ring_inner.hsla()
    }

    pub fn shadows(dark: bool) -> Vec<BoxShadow> {
        // gpui-fast paints BoxShadow slices in forward order (last draws on top),
        // so the 3px outer ring must precede the 1px inner gap ring.
        vec![
            BoxShadow {
                color: Self::outer_color(dark),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(3.0),
                inset: false,
            },
            BoxShadow {
                color: Self::inner_color(dark),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(1.0),
                inset: false,
            },
        ]
    }
}

/// Pajamas 7 z-index elevation layers compiled from `zindex.*` tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ZIndex {
    Base = 0,
    Raised = 1,
    Sticky = 2,
    Dropdown = 3,
    Overlay = 4,
    Header = 200,
    Modal = 9999,
}

impl ZIndex {
    pub fn compiled_layers() -> &'static [(&'static str, i32)] {
        ZINDEX_LAYERS
    }
}
