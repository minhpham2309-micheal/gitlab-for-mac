//! Pajamas `GlMenuDropdown` (`[experimental]`): nested submenus, check/radio items, shortcuts.

use std::rc::Rc;

use gpui_kit::{
    base::Align, div, px, AnyElement, App, ClickEvent, ElementId, Entity, FocusHandle,
    InteractiveElement as _, IntoElement as _, KeyDownEvent, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::base_dropdown::{GlBaseDropdown, GlDropdownColors, GlDropdownWidth};

type MenuSelectCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type OpenCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(Clone)]
pub enum GlMenuItemKind { Action, Checkbox(bool), Radio(bool), Submenu(Vec<GlMenuItem>), Divider }

#[derive(Clone)]
pub struct GlMenuItem {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: Option<SharedString>,
    pub shortcut: Option<SharedString>,
    pub danger: bool,
    pub disabled: bool,
    pub kind: GlMenuItemKind,
    pub on_select: Option<MenuSelectCb>,
}

impl GlMenuItem {
    pub fn action(
        id: impl Into<SharedString>, label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(), label: label.into(), icon: None, shortcut: None,
            danger: false, disabled: false, kind: GlMenuItemKind::Action, on_select: Some(Rc::new(f)),
        }
    }
    pub fn checkbox(
        id: impl Into<SharedString>, label: impl Into<SharedString>, checked: bool,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { kind: GlMenuItemKind::Checkbox(checked), ..Self::action(id, label, f) }
    }
    pub fn radio(
        id: impl Into<SharedString>, label: impl Into<SharedString>, selected: bool,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { kind: GlMenuItemKind::Radio(selected), ..Self::action(id, label, f) }
    }
    pub fn submenu(id: impl Into<SharedString>, label: impl Into<SharedString>, items: Vec<GlMenuItem>) -> Self {
        Self {
            id: id.into(), label: label.into(), icon: None, shortcut: None,
            danger: false, disabled: false, kind: GlMenuItemKind::Submenu(items), on_select: None,
        }
    }
    pub fn divider() -> Self {
        Self {
            id: "div".into(), label: SharedString::default(), icon: None, shortcut: None,
            danger: false, disabled: false, kind: GlMenuItemKind::Divider, on_select: None,
        }
    }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn shortcut(mut self, kbd: impl Into<SharedString>) -> Self { self.shortcut = Some(kbd.into()); self }
    pub fn danger(mut self, d: bool) -> Self { self.danger = d; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
}

/// Pajamas experimental menu dropdown with nested submenu flyouts and shortcut badges.
pub struct GlMenuDropdown {
    id: ElementId,
    open: bool,
    toggle_text: SharedString,
    items: Vec<GlMenuItem>,
    width: GlDropdownWidth,
    align: Align,
    focus_handle: Option<FocusHandle>,
    on_open_change: Option<OpenCb>,
}

impl GlMenuDropdown {
    pub fn new(id: impl Into<ElementId>, open: bool, toggle_text: impl Into<SharedString>, items: Vec<GlMenuItem>) -> Self {
        Self {
            id: id.into(), open, toggle_text: toggle_text.into(), items,
            width: GlDropdownWidth::Md, align: Align::Start, focus_handle: None, on_open_change: None,
        }
    }
    pub fn width(mut self, w: GlDropdownWidth) -> Self { self.width = w; self }
    pub fn align(mut self, a: Align) -> Self { self.align = a; self }
    pub fn track_focus(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (items, on_close, root_id) = (self.items, self.on_open_change.clone(), self.id.clone());
        let sub_id = ElementId::NamedChild(self.id.clone().into(), "active-sub".into());
        let active_sub = window.use_keyed_state(sub_id, cx, |_, _| Option::<SharedString>::None);
        let mut base = GlBaseDropdown::new(self.id, self.open, self.toggle_text).width(self.width).align(self.align);
        if let Some(fh) = self.focus_handle { base = base.track_focus(fh); }
        if let Some(cb) = self.on_open_change { base = base.on_open_change(move |o, w, cx| cb(o, w, cx)); }

        base.panel(move |_window, cx| {
            let open_sub = active_sub.read(cx).clone();
            let sub_keys = active_sub.clone();
            let mut list = div().flex().flex_col().py(px(SpacingScale::S2)).on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if matches!(ev.keystroke.key.to_ascii_lowercase().as_str(), "left" | "arrowleft") {
                    sub_keys.update(cx, |s, cx| { *s = None; cx.notify(); });
                    cx.stop_propagation();
                }
            });
            for (ix, item) in items.iter().enumerate() {
                list = list.child(render_item(&root_id, ix, item, &open_sub, &active_sub, &on_close, cx));
            }
            list.into_any_element()
        })
        .render(window, cx)
    }
}

fn render_item(
    root_id: &ElementId, ix: usize, item: &GlMenuItem, open_sub: &Option<SharedString>,
    active_sub: &Entity<Option<SharedString>>, on_close: &Option<OpenCb>, cx: &App,
) -> AnyElement {
    let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
    let colors = GlDropdownColors::resolve(dark);
    if matches!(item.kind, GlMenuItemKind::Divider) {
        return div().h(px(1.0)).my(px(SpacingScale::S1)).bg(colors.divider).into_any_element();
    }
    let fg = if item.disabled { t.text_disabled.hsla() } else if item.danger { t.text_danger.hsla() } else { colors.item_text };
    let mid = ElementId::NamedChild(root_id.clone().into(), format!("mi-{ix}").into());
    let mut row = div()
        .id(mid).relative().mx(px(SpacingScale::S1)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
        .rounded(BorderRadius::Md.px()).flex().items_center().justify_between().gap(px(SpacingScale::S2))
        .text_size(TypeScale::S300.px()).text_color(fg);

    let mut left = div().flex().items_center().gap(px(SpacingScale::S2));
    match &item.kind {
        GlMenuItemKind::Checkbox(true) => left = left.child(GlIcon::new("check").size(GlIconSize::Px12).color(t.btn_confirm_bg.hsla()).build(cx)),
        GlMenuItemKind::Radio(true) => left = left.child(GlIcon::new("status_success_borderless").size(GlIconSize::Px12).color(t.btn_confirm_bg.hsla()).build(cx)),
        GlMenuItemKind::Checkbox(false) | GlMenuItemKind::Radio(false) => left = left.child(div().w(px(12.0))),
        _ => {}
    }
    if let Some(ic) = &item.icon { left = left.child(GlIcon::new(ic.clone()).size(GlIconSize::Px16).color(fg).build(cx)); }
    row = row.child(left.child(item.label.clone()));

    let mut right = div().flex().items_center().gap(px(SpacingScale::S2));
    if let Some(kbd) = &item.shortcut {
        right = right.child(
            div().px(px(4.0)).py(px(1.0)).rounded(BorderRadius::Sm.px()).bg(t.bg_subtle.hsla())
                .border_1().border_color(t.border_subtle.hsla()).text_size(TypeScale::S100.px())
                .text_color(t.text_subtle.hsla()).child(kbd.clone()),
        );
    }
    if let GlMenuItemKind::Submenu(sub_items) = &item.kind {
        right = right.child(GlIcon::new("chevron-right").size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx));
        let (is_open, sub_id, st_h) = (open_sub.as_ref().is_some_and(|s| s == &item.id), item.id.clone(), active_sub.clone());
        if !item.disabled {
            row = row.cursor_pointer().hover(move |s| s.bg(colors.item_hover_bg)).on_hover(move |h, _, cx| {
                if *h { st_h.update(cx, |s, cx| { *s = Some(sub_id.clone()); cx.notify(); }); }
            });
        }
        if is_open {
            let mut fly = div()
                .absolute().left_full().top_0().ml(px(4.0)).min_w(px(180.0)).py(px(SpacingScale::S2))
                .rounded(BorderRadius::Lg.px()).bg(colors.bg).border_1().border_color(colors.border)
                .shadow(ShadowLevel::Md.box_shadows(dark)).flex().flex_col();
            for (six, si) in sub_items.iter().enumerate() {
                let sid = ElementId::NamedChild(root_id.clone().into(), format!("sub-{ix}-{six}").into());
                fly = fly.child(render_item(&sid, six, si, &None, active_sub, on_close, cx));
            }
            row = row.child(fly);
        }
    } else if !item.disabled {
        let (cb, close_cb, keep) = (item.on_select.clone(), on_close.clone(), matches!(item.kind, GlMenuItemKind::Checkbox(_)));
        row = row.cursor_pointer().hover(move |s| s.bg(colors.item_hover_bg)).on_click(move |ev, w, cx| {
            if let Some(cb) = &cb { cb(ev, w, cx); }
            if !keep && let Some(c) = &close_cb { c(false, w, cx); }
        });
    }
    row.child(right).into_any_element()
}
