//! Pajamas `GlButton` covering 3 categories × 6 variants × 2 sizes powered by
//! compiled `button.*` contextual tokens.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _, PajamasTokens};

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
    let t = PajamasTokens::for_mode(dark);
    let tk = |key: &str, fb: Hsla| token_color(key, dark).unwrap_or(fb);
    let transparent = gpui_kit::transparent_black();

    if matches!(variant, GlButtonVariant::Link | GlButtonVariant::Reset) {
        let fg = if variant == GlButtonVariant::Link { t.text_link.hsla() } else { t.text_default.hsla() };
        return ButtonColors { bg: transparent, bg_hover: t.bg_subtle.hsla(), fg, border: transparent };
    }
    let var_slug = match variant {
        GlButtonVariant::Confirm => "confirm",
        GlButtonVariant::Danger => "danger",
        GlButtonVariant::Dashed => "dashed",
        _ => "default",
    };
    let cat_slug = match category {
        GlButtonCategory::Primary => "primary",
        GlButtonCategory::Secondary => "secondary",
        GlButtonCategory::Tertiary => "tertiary",
    };
    let prefix = if var_slug == "dashed" {
        "button.dashed".to_string()
    } else {
        format!("button.{var_slug}.{cat_slug}")
    };
    let bg = if selected {
        tk(&format!("{prefix}.background.color.active"), t.bg_strong.hsla())
    } else {
        tk(&format!("{prefix}.background.color.default"), t.bg_default.hsla())
    };
    let bg_hover = tk(&format!("{prefix}.background.color.hover"), t.bg_subtle.hsla());
    let fg = tk(&format!("{prefix}.foreground.color.default"), t.text_default.hsla());
    let border = tk(&format!("{prefix}.border.color.default"), transparent);
    ButtonColors { bg, bg_hover, fg, border }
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
    on_click: Option<ClickCb>,
}

impl GlButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: None,
            category: GlButtonCategory::Primary,
            variant: GlButtonVariant::Default,
            size: GlButtonSize::Medium,
            disabled: false,
            loading: false,
            selected: false,
            full_width: false,
            on_click: None,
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

        let mut el = div()
            .id(self.id.clone())
            .h(h)
            .px(px(if icon_only { 6.0 } else { self.size.pad_x_px() }))
            .rounded(BorderRadius::Md.px())
            .border_1()
            .border_color(colors.border)
            .bg(colors.bg)
            .text_color(colors.fg)
            .text_size(TypeScale::S300.px())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(SpacingScale::S2));

        if self.full_width {
            el = el.w_full();
        }
        if inactive {
            el = el.opacity(0.5);
        } else {
            el = el.cursor_pointer().hover(move |s| s.bg(colors.bg_hover));
            if let Some(cb) = self.on_click {
                el = el.on_click(move |ev, window, cx| cb(ev, window, cx));
            }
        }
        if self.loading {
            let load_id = ElementId::NamedChild(self.id.into(), "spinner".into());
            el = el.child(GlLoadingIcon::new(load_id).size(GlLoadingSize::Sm).color(colors.fg).render(cx));
        } else if let Some(icon_name) = self.icon {
            el = el.child(GlIcon::new(icon_name).size(GlIconSize::Px16).color(colors.fg).build(cx));
        }
        if let Some(label) = self.label {
            el = el.child(label);
        }
        el.test_support().into_any_element()
    }
}
