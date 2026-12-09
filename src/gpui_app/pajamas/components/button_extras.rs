//! Pajamas button helpers: `GlButtonGroup`, `GlSorting`, `GlClipboardButton`,
//! `GlCloseButton`, and `GlClearIconButton`.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ClipboardItem, ElementId, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedSortIcon};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, GlIcon, GlIconSize, SpacingScale,
};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys, ActivePajamasTokens as _};

use super::button::{
    resolve_button_colors, resolve_disabled_button_colors, GlButton, GlButtonCategory,
    GlButtonGroupEdge, GlButtonSize, GlButtonVariant,
};
use super::{child_id, keyed_focus_handle, tooltip::GlTooltip};

/// Container joining adjacent buttons horizontally or vertically with collapsed 1px seams.
pub struct GlButtonGroup { id: Option<ElementId>, vertical: bool, children: Vec<AnyElement> }

impl Default for GlButtonGroup {
    fn default() -> Self { Self::new() }
}

impl GlButtonGroup {
    pub fn new() -> Self { Self { id: None, vertical: false, children: Vec::new() } }
    pub fn id(mut self, id: impl Into<ElementId>) -> Self { self.id = Some(id.into()); self }
    pub fn vertical(mut self, vertical: bool) -> Self { self.vertical = vertical; self }
    pub fn child(mut self, el: impl IntoElement) -> Self { self.children.push(el.into_any_element()); self }
    pub fn children(mut self, iter: impl IntoIterator<Item = AnyElement>) -> Self { self.children.extend(iter); self }

    pub fn render(self, _cx: &App) -> AnyElement {
        let mut c = div().flex();
        c = if self.vertical { c.flex_col() } else { c.flex_row().items_center() };
        for (ix, child) in self.children.into_iter().enumerate() {
            let mut slot = div().flex().items_center().child(child);
            if ix > 0 {
                slot = if self.vertical { slot.mt(px(-1.0)) } else { slot.ml(px(-1.0)) };
            }
            c = c.child(slot);
        }
        match self.id {
            Some(id) => c.id(id).role(Role::Group).into_any_element(),
            None => c.into_any_element(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlSortDirection { #[default] Descending, Ascending }

impl GlSortDirection {
    pub const fn toggled(self) -> Self {
        match self { Self::Descending => Self::Ascending, Self::Ascending => Self::Descending }
    }
    pub const fn tooltip(self) -> &'static str {
        match self { Self::Ascending => "Sort direction: Ascending", Self::Descending => "Sort direction: Descending" }
    }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas sorting control pairing a trailing-chevron sort button with `GlAnimatedSortIcon`.
#[derive(Clone)]
pub struct GlSorting {
    id: ElementId,
    field_label: SharedString,
    direction: GlSortDirection,
    size: GlButtonSize,
    disabled: bool,
    on_select_field: Option<ClickCb>,
    on_toggle_direction: Option<ClickCb>,
}

impl GlSorting {
    pub fn new(id: impl Into<ElementId>, field_label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), field_label: field_label.into(), direction: GlSortDirection::Descending,
            size: GlButtonSize::Medium, disabled: false, on_select_field: None, on_toggle_direction: None,
        }
    }
    pub fn direction(mut self, dir: GlSortDirection) -> Self { self.direction = dir; self }
    pub fn size(mut self, size: GlButtonSize) -> Self { self.size = size; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn on_select_field(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_select_field = Some(Rc::new(f)); self
    }
    pub fn on_toggle_direction(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle_direction = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let mut field_btn = GlButton::new(child_id(&self.id, "field"))
            .label(self.field_label).trailing_icon("chevron-down").size(self.size)
            .group_edge(GlButtonGroupEdge::First).disabled(self.disabled);
        if let Some(cb) = self.on_select_field {
            field_btn = field_btn.on_click(move |ev, w, cx| cb(ev, w, cx));
        }

        let colors = if self.disabled {
            resolve_disabled_button_colors(GlButtonCategory::Primary, GlButtonVariant::Default, dark)
        } else {
            resolve_button_colors(GlButtonCategory::Primary, GlButtonVariant::Default, false, dark)
        };
        let is_asc = self.direction == GlSortDirection::Ascending;
        let tip = self.direction.tooltip();
        let dir_id = child_id(&self.id, "dir");
        let dir_fh = keyed_focus_handle(&self.id, "dir-fh", None, window, cx);
        let sort_icon = GlAnimatedSortIcon::new(
            AnimatedIconProps::new(child_id(&self.id, "sort-icon"), is_asc).color(colors.fg),
        )
        .render(window, cx);
        let mut dir_btn = div()
            .id(dir_id).role(Role::Button).aria_label(tip)
            .h(px(self.size.height_px())).px(px(SpacingScale::S3))
            .rounded_r(BorderRadius::Lg.px()).rounded_l_none()
            .border_1().border_color(colors.border).bg(colors.bg).text_color(colors.fg)
            .flex().items_center().justify_center()
            .tooltip(move |w, cx| GlTooltip::new(tip).build(w, cx))
            .child(sort_icon);
        if !self.disabled {
            dir_btn = dir_btn
                .track_focus(&dir_fh)
                .cursor_pointer()
                .hover(move |s| s.bg(colors.bg_hover).border_color(colors.border_hover))
                .active(move |s| s.bg(colors.bg_active).border_color(colors.border_active))
                .focus(move |s| s.shadow(FocusRing::shadows(dark)));
            if let Some(cb) = self.on_toggle_direction {
                dir_btn = dir_btn.on_click(move |ev, w, cx| cb(ev, w, cx));
            }
        }
        GlButtonGroup::new().child(field_btn.render_focusable(window, cx)).child(dir_btn).render(cx)
    }
}

/// One-click copy-to-clipboard icon button (default `Medium`, `"Copy to clipboard"` tooltip, 2s `check` feedback).
pub struct GlClipboardButton { id: ElementId, text: SharedString, size: GlButtonSize }

impl GlClipboardButton {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self { id: id.into(), text: text.into(), size: GlButtonSize::Medium }
    }
    pub fn size(mut self, size: GlButtonSize) -> Self { self.size = size; self }

    fn base_button(id: ElementId, size: GlButtonSize, copied: bool) -> GlButton {
        GlButton::new(id)
            .icon(if copied { "check" } else { "copy-to-clipboard" })
            .category(GlButtonCategory::Tertiary).variant(GlButtonVariant::Default).size(size)
            .tooltip(if copied { "Copied" } else { "Copy to clipboard" })
            .aria_label("Copy to clipboard")
    }

    /// Render with 2000ms `check` feedback state that auto-clears via a window timer.
    pub fn render_interactive(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let state = window.use_keyed_state(child_id(&self.id, "copied-until"), cx, |_, _| (Option::<Instant>::None, 0u64));
        let copied = state.read(cx).0.is_some_and(|t| Instant::now() < t);
        let copy_text = self.text;
        Self::base_button(self.id, self.size, copied)
            .on_click(move |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy_text.to_string()));
                let my_gen = state.update(cx, |s, cx| {
                    s.1 = s.1.wrapping_add(1);
                    s.0 = Some(Instant::now() + Duration::from_millis(2000));
                    cx.notify();
                    s.1
                });
                let state_reset = state.clone();
                window.spawn(cx, async move |cx| {
                    cx.background_executor().timer(Duration::from_millis(2000)).await;
                    let _ = cx.update(|_, cx| {
                        state_reset.update(cx, |s, cx| {
                            if s.1 == my_gen { s.0 = None; cx.notify(); }
                        });
                    });
                }).detach();
            })
            .render_focusable(window, cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let copy_text = self.text;
        Self::base_button(self.id, self.size, false)
            .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy_text.to_string())))
            .render(cx)
    }
}

fn small_tertiary_icon(id: ElementId, icon: &'static str, label: &'static str, on_click: Option<ClickCb>) -> GlButton {
    let mut btn = GlButton::new(id)
        .icon(icon).category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
        .tooltip(label).aria_label(label);
    if let Some(cb) = on_click { btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }
    btn
}

/// Pajamas dismissible close button (`×`) with `aria-label`, tooltip, and optional inherited icon color.
pub struct GlCloseButton { id: ElementId, icon_color: Option<Hsla>, on_dark_surface: bool, on_click: Option<ClickCb> }

impl GlCloseButton {
    pub fn new(id: impl Into<ElementId>) -> Self { Self { id: id.into(), icon_color: None, on_dark_surface: false, on_click: None } }
    pub fn icon_color(mut self, color: Hsla) -> Self { self.icon_color = Some(color); self }
    pub fn on_dark_surface(mut self, dark: bool) -> Self { self.on_dark_surface = dark; self }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_click = Some(Rc::new(f)); self }

    pub fn render_focusable(self, window: &mut Window, cx: &mut App) -> AnyElement {
        if self.icon_color.is_some() { return self.render(cx); }
        small_tertiary_icon(self.id, "close", "Close", self.on_click).render_focusable(window, cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let Some(color) = self.icon_color else {
            return small_tertiary_icon(self.id, "close", "Close", self.on_click).render(cx);
        };
        let hover_dark = self.on_dark_surface || cx.pajamas_is_dark();
        let hover_bg = require_token_color(token_keys::BUTTON_DEFAULT_TERTIARY_BACKGROUND_COLOR_HOVER, hover_dark);
        let mut el = div()
            .id(self.id).role(Role::Button).aria_label("Close")
            .size(px(GlButtonSize::Small.height_px())).flex_shrink_0()
            .rounded(BorderRadius::Lg.px()).cursor_pointer().flex().items_center().justify_center()
            .on_any_mouse_down(|_, w, _| w.prevent_default())
            .tooltip(|w, cx| GlTooltip::new("Close").build(w, cx))
            .hover(move |s| s.bg(hover_bg))
            .child(GlIcon::new("close").size(GlIconSize::Px16).color(color).build(cx));
        if let Some(cb) = self.on_click { el = el.on_click(move |ev, w, cx| { cx.stop_propagation(); cb(ev, w, cx); }); }
        el.test_support().into_any_element()
    }
}

/// Pajamas input clear icon button (`clear`) with `aria-label` and tooltip.
pub struct GlClearIconButton { id: ElementId, on_click: Option<ClickCb> }

impl GlClearIconButton {
    pub fn new(id: impl Into<ElementId>) -> Self { Self { id: id.into(), on_click: None } }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_click = Some(Rc::new(f)); self }
    pub fn render(self, cx: &App) -> AnyElement { small_tertiary_icon(self.id, "clear", "Clear", self.on_click).render(cx) }
}
