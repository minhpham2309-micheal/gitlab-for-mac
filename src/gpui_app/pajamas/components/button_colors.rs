//! Pajamas `GlButton` contextual color resolution (`default`, `hover`, `active`, `selected`, `disabled`).

use gpui_kit::{transparent_black, Hsla};

use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, PajamasTokens};

use super::button::{GlButtonCategory, GlButtonVariant};

#[derive(Debug, Clone, Copy)]
pub struct ButtonColors {
    pub bg: Hsla,
    pub bg_hover: Hsla,
    pub bg_active: Hsla,
    pub fg: Hsla,
    pub fg_hover: Hsla,
    pub fg_active: Hsla,
    pub border: Hsla,
    pub border_hover: Hsla,
    pub border_active: Hsla,
}

/// Resolve disabled button colors (`button.disabled.*`, full opacity `1.0`; transparent bg/border for tertiary/link).
pub fn resolve_disabled_button_colors(
    category: GlButtonCategory,
    variant: GlButtonVariant,
    dark: bool,
) -> ButtonColors {
    let tk = |key: &str| require_token_color(key, dark);
    let fg = tk(k::BUTTON_DISABLED_FOREGROUND_COLOR);
    let transparent_shell = category == GlButtonCategory::Tertiary
        || matches!(variant, GlButtonVariant::Link | GlButtonVariant::Reset);
    let (bg, border) = if transparent_shell {
        (transparent_black(), transparent_black())
    } else {
        (tk(k::BUTTON_DISABLED_BACKGROUND_COLOR), tk(k::BUTTON_DISABLED_BORDER_COLOR))
    };
    ButtonColors {
        bg,
        bg_hover: bg,
        bg_active: bg,
        fg,
        fg_hover: fg,
        fg_active: fg,
        border,
        border_hover: border,
        border_active: border,
    }
}

pub fn resolve_button_colors(
    category: GlButtonCategory,
    variant: GlButtonVariant,
    selected: bool,
    dark: bool,
) -> ButtonColors {
    let tk = |key: &str| require_token_color(key, dark);

    if matches!(variant, GlButtonVariant::Link | GlButtonVariant::Reset) {
        let transparent = transparent_black();
        let (fg, fg_hover, fg_active) = if variant == GlButtonVariant::Link {
            (
                tk(k::BUTTON_LINK_TEXT_COLOR_DEFAULT),
                tk(k::BUTTON_LINK_TEXT_COLOR_HOVER),
                tk(k::BUTTON_LINK_TEXT_COLOR_ACTIVE),
            )
        } else {
            let fg = PajamasTokens::for_mode(dark).text_default.hsla();
            (fg, fg, fg)
        };
        return ButtonColors {
            bg: transparent,
            bg_hover: transparent,
            bg_active: transparent,
            fg,
            fg_hover,
            fg_active,
            border: transparent,
            border_hover: transparent,
            border_active: transparent,
        };
    }

    if selected {
        let (border, border_hover, border_active) = if variant == GlButtonVariant::Dashed {
            let b = tk(k::BUTTON_DASHED_BORDER_COLOR_ACTIVE);
            (b, b, b)
        } else {
            (
                tk(k::BUTTON_SELECTED_BORDER_COLOR_DEFAULT),
                tk(k::BUTTON_SELECTED_BORDER_COLOR_HOVER),
                tk(k::BUTTON_SELECTED_BORDER_COLOR_ACTIVE),
            )
        };
        return ButtonColors {
            bg: tk(k::BUTTON_SELECTED_BACKGROUND_COLOR_DEFAULT),
            bg_hover: tk(k::BUTTON_SELECTED_BACKGROUND_COLOR_HOVER),
            bg_active: tk(k::BUTTON_SELECTED_BACKGROUND_COLOR_ACTIVE),
            fg: tk(k::BUTTON_SELECTED_FOREGROUND_COLOR_DEFAULT),
            fg_hover: tk(k::BUTTON_SELECTED_FOREGROUND_COLOR_HOVER),
            fg_active: tk(k::BUTTON_SELECTED_FOREGROUND_COLOR_ACTIVE),
            border,
            border_hover,
            border_active,
        };
    }

    if variant == GlButtonVariant::Dashed {
        return ButtonColors {
            bg: tk(k::BUTTON_DEFAULT_PRIMARY_BACKGROUND_COLOR_DEFAULT),
            bg_hover: tk(k::BUTTON_DEFAULT_PRIMARY_BACKGROUND_COLOR_HOVER),
            bg_active: tk(k::BUTTON_DEFAULT_PRIMARY_BACKGROUND_COLOR_ACTIVE),
            fg: tk(k::BUTTON_DEFAULT_PRIMARY_FOREGROUND_COLOR_DEFAULT),
            fg_hover: tk(k::BUTTON_DEFAULT_PRIMARY_FOREGROUND_COLOR_HOVER),
            fg_active: tk(k::BUTTON_DEFAULT_PRIMARY_FOREGROUND_COLOR_ACTIVE),
            border: tk(k::BUTTON_DASHED_BORDER_COLOR_DEFAULT),
            border_hover: tk(k::BUTTON_DASHED_BORDER_COLOR_HOVER),
            border_active: tk(k::BUTTON_DASHED_BORDER_COLOR_ACTIVE),
        };
    }

    let var_slug = match variant {
        GlButtonVariant::Confirm => "confirm",
        GlButtonVariant::Danger => "danger",
        _ => "default",
    };
    let cat_slug = match (variant, category) {
        (GlButtonVariant::Default, GlButtonCategory::Secondary) | (_, GlButtonCategory::Primary) => "primary",
        (_, GlButtonCategory::Secondary) => "secondary",
        (_, GlButtonCategory::Tertiary) => "tertiary",
    };
    let prefix = format!("button.{var_slug}.{cat_slug}");
    ButtonColors {
        bg: tk(&format!("{prefix}.background.color.default")),
        bg_hover: tk(&format!("{prefix}.background.color.hover")),
        bg_active: tk(&format!("{prefix}.background.color.active")),
        fg: tk(&format!("{prefix}.foreground.color.default")),
        fg_hover: tk(&format!("{prefix}.foreground.color.hover")),
        fg_active: tk(&format!("{prefix}.foreground.color.active")),
        border: tk(&format!("{prefix}.border.color.default")),
        border_hover: tk(&format!("{prefix}.border.color.hover")),
        border_active: tk(&format!("{prefix}.border.color.active")),
    }
}
