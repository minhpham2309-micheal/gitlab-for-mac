//! Pajamas `GlNavItem` covering `nav` contextual tokens, active pill indicator, badges, and sub-items.

use std::rc::Rc;

use gpui_kit::{
    div, prelude::FluentBuilder as _, px, AnyElement, App, ClickEvent, ElementId, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedChevronRightDownIcon};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _,
};

use super::badge::{GlBadge, GlBadgeVariant};
use super::collapse::GlCollapse;
use super::{child_id, keyed_focus_handle};

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ToggleCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type ActivateCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Resolved Pajamas `nav` contextual colors for [`GlNavItem`].
#[derive(Debug, Clone, Copy)]
pub struct NavItemColors {
    pub indicator: Hsla,
    pub active_bg: Hsla,
    pub hover_bg: Hsla,
    pub selected_hover_bg: Hsla,
    pub press_bg: Hsla,
    pub selected_press_bg: Hsla,
    pub text: Hsla,
    pub hover_text: Hsla,
    pub selected_hover_text: Hsla,
    pub active_text: Hsla,
    pub icon: Hsla,
    pub active_icon: Hsla,
}

impl NavItemColors {
    pub fn resolve(dark: bool) -> Self {
        let tk = |key: &str| require_token_color(key, dark);
        let fg = tk(token_keys::NAV_ITEM_FOREGROUND_COLOR_DEFAULT);
        let active_fg = tk(token_keys::NAV_ITEM_SELECTED_FOREGROUND_COLOR_DEFAULT);
        Self {
            indicator: tk(token_keys::NAV_ITEM_SELECTED_INDICATOR_COLOR),
            active_bg: tk(token_keys::NAV_ITEM_SELECTED_BACKGROUND_COLOR_DEFAULT),
            hover_bg: tk(token_keys::NAV_ITEM_BACKGROUND_COLOR_HOVER),
            selected_hover_bg: tk(token_keys::NAV_ITEM_SELECTED_BACKGROUND_COLOR_HOVER),
            press_bg: tk(token_keys::NAV_ITEM_BACKGROUND_COLOR_ACTIVE),
            selected_press_bg: tk(token_keys::NAV_ITEM_SELECTED_BACKGROUND_COLOR_ACTIVE),
            text: fg,
            hover_text: tk(token_keys::NAV_ITEM_FOREGROUND_COLOR_HOVER),
            selected_hover_text: tk(token_keys::NAV_ITEM_SELECTED_FOREGROUND_COLOR_HOVER),
            active_text: active_fg,
            icon: fg,
            active_icon: active_fg,
        }
    }
}

/// Pajamas sidebar/section navigation item with external `-left:8px` indicator, slots, and child disclosure.
pub struct GlNavItem {
    id: ElementId,
    label: SharedString,
    icon: Option<SharedString>,
    badge: Option<(SharedString, GlBadgeVariant)>,
    left_slot: Option<AnyElement>,
    right_slot: Option<AnyElement>,
    bottom_slot: Option<AnyElement>,
    active: bool,
    disabled: bool,
    expanded: bool,
    indent: usize,
    children_items: Vec<GlNavItem>,
    on_click: Option<ClickCb>,
    on_activate: Option<ActivateCb>,
    on_toggle: Option<ToggleCb>,
}

impl GlNavItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), label: label.into(), icon: None, badge: None,
            left_slot: None, right_slot: None, bottom_slot: None,
            active: false, disabled: false, expanded: false, indent: 0,
            children_items: Vec::new(), on_click: None, on_activate: None, on_toggle: None,
        }
    }

    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn badge(mut self, text: impl Into<SharedString>, variant: GlBadgeVariant) -> Self {
        self.badge = Some((text.into(), variant)); self
    }
    pub fn left_slot(mut self, el: impl IntoElement) -> Self { self.left_slot = Some(el.into_any_element()); self }
    pub fn right_slot(mut self, el: impl IntoElement) -> Self { self.right_slot = Some(el.into_any_element()); self }
    pub fn bottom_slot(mut self, el: impl IntoElement) -> Self { self.bottom_slot = Some(el.into_any_element()); self }
    pub fn active(mut self, active: bool) -> Self { self.active = active; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn expanded(mut self, expanded: bool) -> Self { self.expanded = expanded; self }
    pub fn indent(mut self, indent: usize) -> Self { self.indent = indent; self }
    pub fn children_items(mut self, items: Vec<GlNavItem>) -> Self { self.children_items = items; self }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_click = Some(Rc::new(f)); self }
    pub fn on_activate(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self { self.on_activate = Some(Rc::new(f)); self }
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self { self.on_toggle = Some(Rc::new(f)); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let colors = NavItemColors::resolve(dark);
        let has_children = !self.children_items.is_empty();
        let pad_left = SpacingScale::S3 + (self.indent as f32) * 16.0;
        let text_color = if self.disabled { t.text_disabled.hsla() } else if self.active { colors.active_text } else { colors.text };
        let icon_color = if self.disabled { t.icon_disabled.hsla() } else if self.active { colors.active_icon } else { colors.icon };
        let fh = keyed_focus_handle(&self.id, "fh", None, window, cx);

        let mut row = div()
            .id(self.id.clone())
            .role(Role::Link)
            .aria_selected(self.active)
            .relative()
            .w_full()
            .min_h(px(28.0))
            .flex().items_center().gap(px(SpacingScale::S3))
            .pl(px(pad_left)).pr(px(SpacingScale::S3)).py(px(2.0))
            .rounded(BorderRadius::Lg.px())
            .text_size(TypeScale::S300.px())
            .text_color(text_color)
            .when(self.active, |d| {
                d.bg(colors.active_bg)
                    .font_weight(FontWeightToken::Bold.weight())
                    .child(
                        div()
                            .absolute().left(px(-8.0)).top(px(2.0)).bottom(px(2.0))
                            .w(px(2.0)).rounded(BorderRadius::Full.px()).bg(colors.indicator),
                    )
            });

        if !self.disabled {
            let hover_bg = if self.active { colors.selected_hover_bg } else { colors.hover_bg };
            let hover_fg = if self.active { colors.selected_hover_text } else { colors.hover_text };
            let press_bg = if self.active { colors.selected_press_bg } else { colors.press_bg };
            let (on_click, on_act, on_toggle, expanded) =
                (self.on_click, self.on_activate.clone(), self.on_toggle.clone(), self.expanded);
            let (on_toggle_key, on_act_key) = (self.on_toggle, self.on_activate);
            row = row
                .track_focus(&fh)
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                .active(move |s| s.bg(press_bg).text_color(hover_fg))
                .focus(move |s| s.shadow(FocusRing::shadows(dark)))
                .on_click(move |ev, w, cx| {
                    if has_children && let Some(cb) = &on_toggle { cb(!expanded, w, cx); }
                    if let Some(cb) = &on_click { cb(ev, w, cx); }
                    if let Some(cb) = &on_act { cb(w, cx); }
                })
                .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                        if has_children && let Some(cb) = &on_toggle_key { cb(!expanded, w, cx); }
                        if let Some(cb) = &on_act_key { cb(w, cx); }
                        cx.stop_propagation();
                    }
                });
        }

        if let Some(left) = self.left_slot { row = row.child(left); }
        if let Some(icon) = &self.icon {
            row = row.child(GlIcon::new(icon.clone()).size(GlIconSize::Px16).color(icon_color).build(cx));
        }
        row = row.child(div().flex_1().truncate().child(self.label.clone()));
        if let Some((b_text, b_var)) = self.badge {
            row = row.child(GlBadge::new(child_id(&self.id, "badge")).label(b_text).variant(b_var).render(cx));
        }
        if let Some(right) = self.right_slot { row = row.child(right); }
        if has_children {
            row = row.child(
                GlAnimatedChevronRightDownIcon::new(
                    AnimatedIconProps::new(child_id(&self.id, "chev"), self.expanded).size(GlIconSize::Px12).color(icon_color),
                ).render(window, cx),
            );
        }

        if !has_children && self.bottom_slot.is_none() {
            return row.test_support().into_any_element();
        }
        let mut wrap = div().flex().flex_col().w_full().child(row.test_support());
        if let Some(bottom) = self.bottom_slot { wrap = wrap.child(bottom); }
        if has_children {
            let mut sub = div().flex().flex_col().gap(px(2.0)).mt(px(2.0));
            for child in self.children_items {
                sub = sub.child(child.indent(self.indent + 1).render(window, cx));
            }
            wrap = wrap.child(GlCollapse::new(child_id(&self.id, "sub-collapse"), self.expanded, sub).render(window, cx));
        }
        wrap.into_any_element()
    }
}
