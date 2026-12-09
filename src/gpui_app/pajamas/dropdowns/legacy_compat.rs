//! Legacy `@gitlab/ui` dropdown compatibility wrappers over [`super::disclosure`].

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::disclosure::{GlDisclosureDropdown, GlDisclosureDropdownGroup, GlDisclosureDropdownItem};
use super::dropdown_colors::{menu_divider, GlDropdownColors};

/// Legacy compat alias (`@gitlab/ui` `GlDropdownItem`).
pub type GlDropdownItem = GlDisclosureDropdownItem;

/// Legacy compat helper for `GlDropdownSectionHeader` (`14px`, `text_strong`, `600`).
pub struct GlDropdownSectionHeader {
    pub text: SharedString,
}

impl GlDropdownSectionHeader {
    pub fn new(text: impl Into<SharedString>) -> Self { Self { text: text.into() } }

    pub fn into_item(self, id: impl Into<SharedString>) -> GlDisclosureDropdownItem {
        let txt = self.text;
        GlDisclosureDropdownItem::custom(id, move |_, cx| {
            let t = cx.pajamas();
            div()
                .px(px(SpacingScale::S4))
                .py(px(SpacingScale::S2))
                .text_size(TypeScale::S300.px())
                .font_weight(FontWeightToken::Bold.weight())
                .text_color(t.text_strong.hsla())
                .child(txt.clone())
                .into_any_element()
        })
    }
}

/// Legacy compat helper for `GlDropdownDivider` (`dropdown.divider.color`).
pub struct GlDropdownDivider;

impl GlDropdownDivider {
    pub fn into_item(id: impl Into<SharedString>) -> GlDisclosureDropdownItem {
        GlDisclosureDropdownItem::custom(id, |_, cx| {
            menu_divider(GlDropdownColors::resolve(cx.pajamas_is_dark()).divider).into_any_element()
        })
    }
}

/// Legacy compat helper for `GlDropdownText` (`14px`).
pub struct GlDropdownText {
    pub text: SharedString,
}

impl GlDropdownText {
    pub fn new(text: impl Into<SharedString>) -> Self { Self { text: text.into() } }

    pub fn into_item(self, id: impl Into<SharedString>) -> GlDisclosureDropdownItem {
        let txt = self.text;
        GlDisclosureDropdownItem::custom(id, move |_, cx| {
            div()
                .px(px(SpacingScale::S4))
                .py(px(SpacingScale::S3))
                .text_size(TypeScale::S300.px())
                .text_color(cx.pajamas().text_subtle.hsla())
                .child(txt.clone())
                .into_any_element()
        })
    }
}

type FormBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Legacy compat helper for `GlDropdownForm`.
pub struct GlDropdownForm {
    builder: FormBuilder,
}

impl GlDropdownForm {
    pub fn new(build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        Self { builder: Rc::new(build) }
    }

    pub fn into_item(self, id: impl Into<SharedString>) -> GlDisclosureDropdownItem {
        let b = self.builder;
        GlDisclosureDropdownItem::custom(id, move |w, cx| {
            div().p(px(SpacingScale::S4)).child(b(w, cx)).into_any_element()
        })
    }
}

/// Thin legacy compat wrapper mapping `@gitlab/ui` `GlDropdown` onto [`GlDisclosureDropdown`].
pub struct GlDropdown {
    inner: GlDisclosureDropdown,
    items: Vec<GlDisclosureDropdownItem>,
}

impl GlDropdown {
    pub fn new(id: impl Into<ElementId>, open: bool, text: impl Into<SharedString>) -> Self {
        Self { inner: GlDisclosureDropdown::new(id, open, text), items: Vec::new() }
    }
    pub fn item(mut self, item: GlDisclosureDropdownItem) -> Self { self.items.push(item); self }
    pub fn action(
        mut self, id: impl Into<SharedString>, text: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.items.push(GlDisclosureDropdownItem::action(id, text, f));
        self
    }
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.inner = self.inner.on_open_change(f);
        self
    }
    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        self.inner.group(GlDisclosureDropdownGroup::new(self.items)).render(window, cx)
    }
}
