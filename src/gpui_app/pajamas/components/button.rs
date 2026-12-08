//! Pajamas `GlButton` covering 3 categories × 6 variants × 2 sizes powered by
//! compiled `button.*` contextual tokens.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _, PajamasTokens,
};

use super::tooltip_popover::GlTooltip;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlButtonCategory { #[default] Primary, Secondary, Tertiary }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlButtonVariant { #[default] Default, Confirm, Danger, Dashed, Link, Reset }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlButtonSize { Small, #[default] Medium }

impl GlButtonSize {
    pub const fn height_px(self) -> f32 {
        match self {
            Self::Small => 24.0,
            Self::Medium => 32.0,
        }
    }

    pub const fn pad_x_px(self) -> f32 {
        match self {
            Self::Small => SpacingScale::S3,
            Self::Medium => SpacingScale::S4,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ButtonColors {
    pub bg: Hsla,
    pub bg_hover: Hsla,
    pub fg: Hsla,
    pub border: Hsla,
}

pub fn resolve_button_colors(
    category: GlButtonCategory,
    variant: GlButtonVariant,
    selected: bool,
    dark: bool,
) -> ButtonColors {
    let tk = |key: &str| require_token_color(key, dark);

    if matches!(variant, GlButtonVariant::Link | GlButtonVariant::Reset) {
        let t = PajamasTokens::for_mode(dark);
        let transparent = gpui_kit::transparent_black();
        let fg = if variant == GlButtonVariant::Link {
            tk(token_keys::BUTTON_LINK_TEXT_COLOR_DEFAULT)
        } else {
            t.text_default.hsla()
        };
        return ButtonColors { bg: transparent, bg_hover: t.bg_subtle.hsla(), fg, border: transparent };
    }
    if selected {
        let border_k = if variant == GlButtonVariant::Dashed {
            token_keys::BUTTON_DASHED_BORDER_COLOR_ACTIVE
        } else {
            token_keys::BUTTON_SELECTED_BORDER_COLOR_DEFAULT
        };
        return ButtonColors {
            bg: tk(token_keys::BUTTON_SELECTED_BACKGROUND_COLOR_DEFAULT),
            bg_hover: tk(token_keys::BUTTON_SELECTED_BACKGROUND_COLOR_HOVER),
            fg: tk(token_keys::BUTTON_SELECTED_FOREGROUND_COLOR_DEFAULT),
            border: tk(border_k),
        };
    }
    if variant == GlButtonVariant::Dashed {
        return ButtonColors {
            bg: tk(token_keys::BUTTON_DEFAULT_PRIMARY_BACKGROUND_COLOR_DEFAULT),
            bg_hover: tk(token_keys::BUTTON_DEFAULT_PRIMARY_BACKGROUND_COLOR_HOVER),
            fg: tk(token_keys::BUTTON_DEFAULT_PRIMARY_FOREGROUND_COLOR_DEFAULT),
            border: tk(token_keys::BUTTON_DASHED_BORDER_COLOR_DEFAULT),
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
        fg: tk(&format!("{prefix}.foreground.color.default")),
        border: tk(&format!("{prefix}.border.color.default")),
    }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas button primitive supporting loading, selected, disabled, and icon slots.
#[derive(Clone)]
pub struct GlButton {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<SharedString>,
    category: GlButtonCategory,
    variant: GlButtonVariant,
    size: GlButtonSize,
    disabled: bool,
    loading: bool,
    selected: bool,
    full_width: bool,
    tooltip: Option<SharedString>,
    on_click: Option<ClickCb>,
}

impl GlButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(), label: None, icon: None,
            category: GlButtonCategory::Primary, variant: GlButtonVariant::Default, size: GlButtonSize::Medium,
            disabled: false, loading: false, selected: false, full_width: false,
            tooltip: None, on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self { self.label = Some(label.into()); self }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn category(mut self, c: GlButtonCategory) -> Self { self.category = c; self }
    pub fn variant(mut self, v: GlButtonVariant) -> Self { self.variant = v; self }
    pub fn size(mut self, s: GlButtonSize) -> Self { self.size = s; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn loading(mut self, l: bool) -> Self { self.loading = l; self }
    pub fn selected(mut self, s: bool) -> Self { self.selected = s; self }
    pub fn full_width(mut self, f: bool) -> Self { self.full_width = f; self }
    pub fn tooltip(mut self, tip: impl Into<SharedString>) -> Self { self.tooltip = Some(tip.into()); self }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let colors = resolve_button_colors(self.category, self.variant, self.selected, dark);
        let inactive = self.disabled || self.loading;
        let icon_only = self.label.is_none() && self.icon.is_some();
        let h = px(self.size.height_px());
        let text_sz = if self.size == GlButtonSize::Small { TypeScale::S200.px() } else { TypeScale::S300.px() };

        let mut el = div()
            .id(self.id.clone()).h(h).flex_shrink_0()
            .rounded(BorderRadius::Md.px()).border_1().border_color(colors.border)
            .bg(colors.bg).text_color(colors.fg).text_size(text_sz)
            .font_weight(FontWeightToken::Medium.weight())
            .flex().items_center().justify_center().gap(px(SpacingScale::S2));
        el = if icon_only { el.w(h) } else { el.px(px(self.size.pad_x_px())) };
        if let Some(tip) = self.tooltip {
            el = el.tooltip(move |w, cx| GlTooltip::new(tip.clone()).build(w, cx));
        }

        if self.full_width { el = el.w_full(); }
        if inactive {
            el = el.opacity(0.5);
        } else {
            el = el.cursor_pointer().hover(move |s| s.bg(colors.bg_hover));
            if let Some(cb) = self.on_click { el = el.on_click(move |ev, window, cx| cb(ev, window, cx)); }
        }
        if self.loading {
            let load_id = ElementId::NamedChild(self.id.into(), "spinner".into());
            el = el.child(GlLoadingIcon::new(load_id).size(GlLoadingSize::Sm).color(colors.fg).render(cx));
        } else if let Some(icon_name) = self.icon {
            el = el.child(GlIcon::new(icon_name).size(GlIconSize::Px16).color(colors.fg).build(cx));
        }
        if let Some(label) = self.label { el = el.child(label); }
        el.test_support().into_any_element()
    }
}
