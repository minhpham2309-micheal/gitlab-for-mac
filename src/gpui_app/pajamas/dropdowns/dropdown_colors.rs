//! Shared Pajamas `dropdown.*` contextual tokens, width presets, and scroll scrim helpers.

use gpui_kit::{
    div, px, Div, ElementId, Hsla, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, Styled as _,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, PajamasTokens};

/// Fixed (`248px` Md) or fluid (`248–456px`) panel width presets for Pajamas dropdowns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlDropdownWidth { #[default] Fluid, Sm, Md, Lg }

impl GlDropdownWidth {
    pub const fn min_width_px(self) -> f32 {
        match self {
            Self::Sm => 200.0,
            Self::Fluid | Self::Md => 248.0,
            Self::Lg => 320.0,
        }
    }

    pub const fn max_width_px(self) -> f32 {
        match self {
            Self::Sm => 200.0,
            Self::Md => 248.0,
            Self::Fluid | Self::Lg => 456.0,
        }
    }
}

/// Resolved Pajamas `dropdown.*` & `action.danger.*` contextual tokens.
#[derive(Debug, Clone, Copy)]
pub struct GlDropdownColors {
    pub bg: Hsla,
    pub border: Hsla,
    pub divider: Hsla,
    pub search_bg: Hsla,
    pub item_hover_bg: Hsla,
    pub item_focus_bg: Hsla,
    pub item_active_bg: Hsla,
    pub selected_bg: Hsla,
    pub selected_hover_bg: Hsla,
    pub selected_focus_bg: Hsla,
    pub selected_active_bg: Hsla,
    pub selected_indicator: Hsla,
    pub item_text: Hsla,
    pub item_disabled_text: Hsla,
    pub header_text: Hsla,
    pub danger_fg: Hsla,
    pub danger_hover_bg: Hsla,
    pub danger_hover_fg: Hsla,
}

impl GlDropdownColors {
    pub fn resolve(dark: bool) -> Self {
        let t = PajamasTokens::for_mode(dark);
        let tk = |key: &str| require_token_color(key, dark);
        Self {
            bg: tk(k::DROPDOWN_BACKGROUND_COLOR),
            border: tk(k::DROPDOWN_BORDER_COLOR),
            divider: tk(k::DROPDOWN_DIVIDER_COLOR),
            search_bg: tk(k::DROPDOWN_SEARCH_BACKGROUND_COLOR),
            item_hover_bg: tk(k::DROPDOWN_OPTION_BACKGROUND_COLOR_UNSELECTED_HOVER),
            item_focus_bg: tk(k::DROPDOWN_OPTION_BACKGROUND_COLOR_UNSELECTED_FOCUS),
            item_active_bg: tk(k::DROPDOWN_OPTION_BACKGROUND_COLOR_UNSELECTED_ACTIVE),
            selected_bg: tk(k::DROPDOWN_OPTION_BACKGROUND_COLOR_SELECTED_DEFAULT),
            selected_hover_bg: tk(k::DROPDOWN_OPTION_BACKGROUND_COLOR_SELECTED_HOVER),
            selected_focus_bg: tk(k::DROPDOWN_OPTION_BACKGROUND_COLOR_SELECTED_FOCUS),
            selected_active_bg: tk(k::DROPDOWN_OPTION_BACKGROUND_COLOR_SELECTED_ACTIVE),
            selected_indicator: tk(k::DROPDOWN_OPTION_INDICATOR_COLOR_SELECTED_DEFAULT),
            item_text: tk(k::DROPDOWN_OPTION_TEXT_COLOR_DEFAULT),
            item_disabled_text: tk(k::DROPDOWN_OPTION_TEXT_COLOR_DISABLED),
            header_text: t.text_strong.hsla(),
            danger_fg: tk(k::ACTION_DANGER_FOREGROUND_COLOR_DEFAULT),
            danger_hover_bg: tk(k::ACTION_DANGER_BACKGROUND_COLOR_HOVER),
            danger_hover_fg: tk(k::ACTION_DANGER_FOREGROUND_COLOR_HOVER),
        }
    }

    pub(super) fn item_fg(self, disabled: bool, danger: bool) -> Hsla {
        if disabled { self.item_disabled_text } else if danger { self.danger_fg } else { self.item_text }
    }
}

/// Shared row container for interactive dropdown menu items (`14px`, `4px` radius, `12px×8px` padding).
pub(super) fn menu_item_row(id: ElementId, fg: Hsla) -> Stateful<Div> {
    div()
        .id(id)
        .mx(px(SpacingScale::S1))
        .px(px(SpacingScale::S4))
        .py(px(SpacingScale::S3))
        .rounded(BorderRadius::Md.px())
        .flex()
        .items_center()
        .justify_between()
        .gap(px(SpacingScale::S2))
        .text_size(TypeScale::S300.px())
        .text_color(fg)
}

/// Bordered header/footer slot wrapper inside dropdown panels.
pub(super) fn menu_slot_box(top_border: bool, divider: Hsla) -> Div {
    let base = div().px(px(SpacingScale::S4)).py(px(SpacingScale::S2)).border_color(divider);
    if top_border { base.border_t_1() } else { base.border_b_1() }
}

/// Subtle sticky hairline scroll scrim at top or bottom of overflowing dropdown lists.
pub(super) fn scroll_scrim(top: bool, divider: Hsla) -> Div {
    let d = div().w_full().h(px(1.0)).bg(divider);
    if top { d.mb(px(2.0)) } else { d.mt(px(2.0)) }
}

/// Horizontal `1px` hairline divider between dropdown sections.
pub(super) fn menu_divider(divider: Hsla) -> Div {
    div().h(px(1.0)).my(px(SpacingScale::S1)).bg(divider)
}

/// Bold `12px` section heading inside grouped dropdown lists.
pub(super) fn section_header(label: SharedString, color: Hsla) -> Div {
    div()
        .px(px(SpacingScale::S4))
        .py(px(SpacingScale::S2))
        .text_size(TypeScale::S100.px())
        .font_weight(FontWeightToken::Bold.weight())
        .text_color(color)
        .child(label)
}
