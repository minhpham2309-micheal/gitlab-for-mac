//! Pajamas `GlNavItem` covering `nav` contextual tokens, active pill indicator, badges, and sub-items.

use std::rc::Rc;

use gpui_kit::{
    div, prelude::FluentBuilder as _, px, AnyElement, App, ClickEvent, ElementId, Hsla,
    InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedChevronRightDownIcon};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _,
};

use super::badge::{GlBadge, GlBadgeVariant};
use super::collapse::GlCollapse;

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ToggleCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Resolved Pajamas `nav` contextual colors for [`GlNavItem`].
#[derive(Debug, Clone, Copy)]
pub struct NavItemColors {
    pub indicator: Hsla,
    pub active_bg: Hsla,
    pub hover_bg: Hsla,
    pub text: Hsla,
    pub hover_text: Hsla,
    pub active_text: Hsla,
    pub icon: Hsla,
    pub active_icon: Hsla,
}

impl NavItemColors {
    pub fn resolve(dark: bool) -> Self {
        let fg = require_token_color(token_keys::NAV_ITEM_FOREGROUND_COLOR_DEFAULT, dark);
        let active_fg = require_token_color(token_keys::NAV_ITEM_SELECTED_FOREGROUND_COLOR_DEFAULT, dark);
        Self {
            indicator: require_token_color(token_keys::NAV_ITEM_SELECTED_INDICATOR_COLOR, dark),
            active_bg: require_token_color(token_keys::NAV_ITEM_SELECTED_BACKGROUND_COLOR_DEFAULT, dark),
            hover_bg: require_token_color(token_keys::NAV_ITEM_BACKGROUND_COLOR_HOVER, dark),
            text: fg,
            hover_text: require_token_color(token_keys::NAV_ITEM_FOREGROUND_COLOR_HOVER, dark),
            active_text: active_fg,
            icon: fg,
            active_icon: active_fg,
        }
    }
}

/// Pajamas sidebar/section navigation item with active pill indicator, counter badge, and child disclosure.
pub struct GlNavItem {
    id: ElementId,
    label: SharedString,
    icon: Option<SharedString>,
    badge: Option<(SharedString, GlBadgeVariant)>,
    active: bool,
    disabled: bool,
    expanded: bool,
    indent: usize,
    children_items: Vec<GlNavItem>,
    on_click: Option<ClickCb>,
    on_toggle: Option<ToggleCb>,
}

impl GlNavItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            active: false,
            disabled: false,
            expanded: false,
            indent: 0,
            children_items: Vec::new(),
            on_click: None,
            on_toggle: None,
        }
    }

    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn badge(mut self, text: impl Into<SharedString>, variant: GlBadgeVariant) -> Self {
        self.badge = Some((text.into(), variant));
        self
    }
    pub fn active(mut self, active: bool) -> Self { self.active = active; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn expanded(mut self, expanded: bool) -> Self { self.expanded = expanded; self }
    pub fn indent(mut self, indent: usize) -> Self { self.indent = indent; self }
    pub fn children_items(mut self, items: Vec<GlNavItem>) -> Self { self.children_items = items; self }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let colors = NavItemColors::resolve(cx.pajamas_is_dark());
        let has_children = !self.children_items.is_empty();
        let pad_left = SpacingScale::S3 + (self.indent as f32) * 16.0;
        let text_color = if self.active { colors.active_text } else { colors.text };
        let icon_color = if self.active { colors.active_icon } else { colors.icon };

        let mut row = div()
            .id(self.id.clone())
            .relative()
            .w_full()
            .flex()
            .items_center()
            .gap(px(SpacingScale::S3))
            .pl(px(pad_left))
            .pr(px(SpacingScale::S3))
            .py(px(SpacingScale::S2))
            .rounded(BorderRadius::Md.px())
            .text_size(TypeScale::S300.px())
            .text_color(text_color)
            .when(self.active, |d| {
                d.bg(colors.active_bg)
                    .font_weight(FontWeightToken::Bold.weight())
                    .child(
                        div()
                            .absolute()
                            .left(px(2.0))
                            .top(px(5.0))
                            .bottom(px(5.0))
                            .w(px(3.0))
                            .rounded(BorderRadius::Full.px())
                            .bg(colors.indicator),
                    )
            });

        if !self.disabled {
            row = row.cursor_pointer().hover(move |s| s.bg(colors.hover_bg).text_color(colors.hover_text));
            let on_click = self.on_click.clone();
            let on_toggle = self.on_toggle.clone();
            let expanded = self.expanded;
            row = row.on_click(move |ev, w, cx| {
                if has_children && let Some(cb) = &on_toggle { cb(!expanded, w, cx); }
                if let Some(cb) = &on_click { cb(ev, w, cx); }
            });
        } else {
            row = row.opacity(0.55);
        }

        if let Some(icon) = &self.icon {
            row = row.child(GlIcon::new(icon.clone()).size(GlIconSize::Px16).color(icon_color).build(cx));
        }
        row = row.child(div().flex_1().truncate().child(self.label.clone()));

        if let Some((b_text, b_var)) = self.badge {
            let bid = ElementId::NamedChild(self.id.clone().into(), "badge".into());
            row = row.child(GlBadge::new(bid).label(b_text).variant(b_var).render(cx));
        }
        if has_children {
            let cid = ElementId::NamedChild(self.id.clone().into(), "chev".into());
            row = row.child(
                GlAnimatedChevronRightDownIcon::new(
                    AnimatedIconProps::new(cid, self.expanded).size(GlIconSize::Px12).color(icon_color),
                )
                .render(window, cx),
            );
        }

        if !has_children {
            return row.into_any_element();
        }
        let mut sub = div().flex().flex_col().gap(px(2.0)).mt(px(2.0));
        for child in self.children_items {
            sub = sub.child(child.indent(self.indent + 1).render(window, cx));
        }
        let col_id = ElementId::NamedChild(self.id.into(), "sub-collapse".into());
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(row)
            .child(GlCollapse::new(col_id, self.expanded, sub).render(window, cx))
            .into_any_element()
    }
}
