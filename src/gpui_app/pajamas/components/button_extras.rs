//! Pajamas button helpers: `GlButtonGroup`, `GlSorting`, `GlClipboardButton`,
//! `GlCloseButton`, and `GlClearIconButton`.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ClipboardItem, ElementId, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedSortIcon};
use crate::gpui_app::pajamas::foundations::{BorderRadius, GlIcon, GlIconSize, SpacingScale};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys, ActivePajamasTokens as _};

use super::button::{GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant};

/// Container joining adjacent buttons horizontally or vertically with shared borders.
pub struct GlButtonGroup {
    vertical: bool,
    children: Vec<AnyElement>,
}

impl Default for GlButtonGroup {
    fn default() -> Self { Self::new() }
}

impl GlButtonGroup {
    pub fn new() -> Self { Self { vertical: false, children: Vec::new() } }
    pub fn vertical(mut self, vertical: bool) -> Self { self.vertical = vertical; self }
    pub fn child(mut self, el: impl IntoElement) -> Self { self.children.push(el.into_any_element()); self }
    pub fn children(mut self, iter: impl IntoIterator<Item = AnyElement>) -> Self {
        self.children.extend(iter);
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut c = div().flex().rounded(BorderRadius::Md.px()).border_1().border_color(t.border_default.hsla()).overflow_hidden();
        c = if self.vertical { c.flex_col() } else { c.flex_row().items_center() };
        c.children(self.children).into_any_element()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlSortDirection { #[default] Descending, Ascending }

impl GlSortDirection {
    pub const fn toggled(self) -> Self {
        match self { Self::Descending => Self::Ascending, Self::Ascending => Self::Descending }
    }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas sorting control pairing a sort-field button with `GlAnimatedSortIcon`.
#[derive(Clone)]
pub struct GlSorting {
    id: ElementId,
    field_label: SharedString,
    direction: GlSortDirection,
    on_select_field: Option<ClickCb>,
    on_toggle_direction: Option<ClickCb>,
}

impl GlSorting {
    pub fn new(id: impl Into<ElementId>, field_label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            field_label: field_label.into(),
            direction: GlSortDirection::Descending,
            on_select_field: None,
            on_toggle_direction: None,
        }
    }

    pub fn direction(mut self, dir: GlSortDirection) -> Self { self.direction = dir; self }
    pub fn on_select_field(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_select_field = Some(Rc::new(f));
        self
    }
    pub fn on_toggle_direction(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle_direction = Some(Rc::new(f));
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let field_id = ElementId::NamedChild(self.id.clone().into(), "field".into());
        let dir_id = ElementId::NamedChild(self.id.clone().into(), "dir".into());
        let icon_id = ElementId::NamedChild(self.id.into(), "sort-icon".into());

        let mut field_btn = GlButton::new(field_id).label(self.field_label).icon("chevron-down");
        if let Some(cb) = self.on_select_field {
            field_btn = field_btn.on_click(move |ev, w, cx| cb(ev, w, cx));
        }

        let is_asc = self.direction == GlSortDirection::Ascending;
        let sort_icon = GlAnimatedSortIcon::new(AnimatedIconProps::new(icon_id, is_asc)).render(window, cx);
        let mut dir_btn = div()
            .id(dir_id).h(px(GlButtonSize::Medium.height_px())).px(px(SpacingScale::S3))
            .flex().items_center().justify_center()
            .border_l_1().border_color(t.border_default.hsla()).bg(t.bg_default.hsla())
            .cursor_pointer().hover(|s| s.bg(t.bg_subtle.hsla())).child(sort_icon);
        if let Some(cb) = self.on_toggle_direction { dir_btn = dir_btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }

        GlButtonGroup::new().child(field_btn.render(cx)).child(dir_btn).render(cx)
    }
}

/// One-click copy-to-clipboard icon button.
pub struct GlClipboardButton { id: ElementId, text: SharedString, size: GlButtonSize }

impl GlClipboardButton {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self { id: id.into(), text: text.into(), size: GlButtonSize::Small }
    }
    pub fn size(mut self, size: GlButtonSize) -> Self { self.size = size; self }

    pub fn render(self, cx: &App) -> AnyElement {
        let copy_text = self.text;
        GlButton::new(self.id)
            .icon("copy-to-clipboard").category(GlButtonCategory::Tertiary)
            .variant(GlButtonVariant::Default).size(self.size)
            .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy_text.to_string())))
            .render(cx)
    }
}

/// Pajamas dismissible close button (`×`), optionally inheriting icon color on tinted surfaces.
pub struct GlCloseButton { id: ElementId, icon_color: Option<Hsla>, on_click: Option<ClickCb> }

impl GlCloseButton {
    pub fn new(id: impl Into<ElementId>) -> Self { Self { id: id.into(), icon_color: None, on_click: None } }
    pub fn icon_color(mut self, color: Hsla) -> Self { self.icon_color = Some(color); self }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        if let Some(color) = self.icon_color {
            let hover_bg = require_token_color(token_keys::BUTTON_DEFAULT_TERTIARY_BACKGROUND_COLOR_HOVER, cx.pajamas_is_dark());
            let mut el = div()
                .id(self.id).size(px(GlButtonSize::Small.height_px())).flex_shrink_0()
                .rounded(BorderRadius::Md.px()).cursor_pointer().flex().items_center().justify_center()
                .hover(move |s| s.bg(hover_bg))
                .child(GlIcon::new("close").size(GlIconSize::Px16).color(color).build(cx));
            if let Some(cb) = self.on_click { el = el.on_click(move |ev, w, cx| cb(ev, w, cx)); }
            return el.test_support().into_any_element();
        }
        let mut btn = GlButton::new(self.id).icon("close").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
        if let Some(cb) = self.on_click { btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        btn.render(cx)
    }
}

/// Pajamas input clear icon button (`clear`).
pub struct GlClearIconButton { id: ElementId, on_click: Option<ClickCb> }

impl GlClearIconButton {
    pub fn new(id: impl Into<ElementId>) -> Self { Self { id: id.into(), on_click: None } }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let mut btn = GlButton::new(self.id).icon("clear").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
        if let Some(cb) = self.on_click { btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        btn.render(cx)
    }
}
