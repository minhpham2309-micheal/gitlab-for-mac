//! Pajamas `GlMenuDropdown`: in-place drill-down submenu with `chevron-left` back header,
//! `check` radio/checkbox indicators, and keyboard shortcuts.

use std::rc::Rc;

use gpui_kit::{
    base::Align, div, px, AnyElement, App, ClickEvent, ElementId, Entity, FocusHandle,
    InteractiveElement as _, IntoElement as _, KeyDownEvent, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::base_dropdown::GlBaseDropdown;
use super::dropdown_colors::{menu_divider, menu_item_row, GlDropdownColors, GlDropdownWidth};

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
    fn with_kind(
        id: impl Into<SharedString>, label: impl Into<SharedString>,
        kind: GlMenuItemKind, on_select: Option<MenuSelectCb>,
    ) -> Self {
        Self { id: id.into(), label: label.into(), icon: None, shortcut: None, danger: false, disabled: false, kind, on_select }
    }
    pub fn action(
        id: impl Into<SharedString>, label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self::with_kind(id, label, GlMenuItemKind::Action, Some(Rc::new(f)))
    }
    pub fn checkbox(
        id: impl Into<SharedString>, label: impl Into<SharedString>, checked: bool,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self::with_kind(id, label, GlMenuItemKind::Checkbox(checked), Some(Rc::new(f)))
    }
    pub fn radio(
        id: impl Into<SharedString>, label: impl Into<SharedString>, selected: bool,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self::with_kind(id, label, GlMenuItemKind::Radio(selected), Some(Rc::new(f)))
    }
    pub fn submenu(id: impl Into<SharedString>, label: impl Into<SharedString>, items: Vec<GlMenuItem>) -> Self {
        Self::with_kind(id, label, GlMenuItemKind::Submenu(items), None)
    }
    pub fn divider() -> Self {
        Self::with_kind("div", SharedString::default(), GlMenuItemKind::Divider, None)
    }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn shortcut(mut self, kbd: impl Into<SharedString>) -> Self { self.shortcut = Some(kbd.into()); self }
    pub fn danger(mut self, d: bool) -> Self { self.danger = d; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
}

/// Pajamas menu dropdown with in-place submenu drill-down, `chevron-left` back header, and shortcuts.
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
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self { self.on_open_change = Some(Rc::new(f)); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (items, root_id) = (self.items, self.id.clone());
        let path_st = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "menu-path".into()), cx, |_, _| Vec::<SharedString>::new(),
        );
        let path_reset = path_st.clone();
        let ext_open = self.on_open_change;
        let on_close: OpenCb = Rc::new(move |o, w, cx| {
            if !o { path_reset.update(cx, |p, cx| { p.clear(); cx.notify(); }); }
            if let Some(cb) = &ext_open { cb(o, w, cx); }
        });
        let path_key = path_st.clone();
        let mut base = GlBaseDropdown::new(self.id, self.open, self.toggle_text).width(self.width).align(self.align)
            .on_open_change({ let c = on_close.clone(); move |o, w, cx| c(o, w, cx) })
            .on_panel_key_down(move |ev: &KeyDownEvent, _, cx| {
                let m = &ev.keystroke.modifiers;
                if m.platform || m.control || m.alt { return; }
                if matches!(ev.keystroke.key.to_ascii_lowercase().as_str(), "left" | "arrowleft") && !path_key.read(cx).is_empty() {
                    path_key.update(cx, |p, cx| { p.pop(); cx.notify(); });
                    cx.stop_propagation();
                }
            });
        if let Some(fh) = self.focus_handle { base = base.track_focus(fh); }

        base.panel(move |_window, cx| {
            let colors = GlDropdownColors::resolve(cx.pajamas_is_dark());
            let path = path_st.read(cx).clone();
            let (title, active_items) = resolve_submenu(&items, &path);
            let mut list = div().flex().flex_col().py(px(SpacingScale::S2));
            if let Some(back_title) = title {
                let path_back = path_st.clone();
                list = list.child(
                    div().id(ElementId::NamedChild(root_id.clone().into(), "menu-back".into()))
                        .mx(px(SpacingScale::S1)).mb(px(SpacingScale::S1)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
                        .border_b_1().border_color(colors.divider).flex().items_center().gap(px(SpacingScale::S2))
                        .cursor_pointer().hover(move |s| s.bg(colors.item_hover_bg))
                        .text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight()).text_color(colors.header_text)
                        .child(GlIcon::new("chevron-left").size(GlIconSize::Px16).color(colors.header_text).build(cx))
                        .child(back_title)
                        .on_click(move |_, _, cx| path_back.update(cx, |p, cx| { p.pop(); cx.notify(); })),
                );
            }
            for (ix, item) in active_items.iter().enumerate() {
                list = list.child(render_item(&root_id, ix, item, colors, &path_st, &on_close, cx));
            }
            list.into_any_element()
        }).render(window, cx)
    }
}

fn resolve_submenu<'a>(root: &'a [GlMenuItem], path: &[SharedString]) -> (Option<SharedString>, &'a [GlMenuItem]) {
    let mut cur = root;
    let mut title = None;
    for seg in path {
        let Some(found) = cur.iter().find(|it| &it.id == seg) else { break; };
        if let GlMenuItemKind::Submenu(sub) = &found.kind {
            title = Some(found.label.clone());
            cur = sub;
        }
    }
    (title, cur)
}

fn render_item(
    root_id: &ElementId, ix: usize, item: &GlMenuItem, colors: GlDropdownColors,
    path_st: &Entity<Vec<SharedString>>, on_close: &OpenCb, cx: &App,
) -> AnyElement {
    let t = cx.pajamas();
    if matches!(item.kind, GlMenuItemKind::Divider) {
        return menu_divider(colors.divider).into_any_element();
    }
    let fg = colors.item_fg(item.disabled, item.danger);
    let mid = ElementId::NamedChild(root_id.clone().into(), format!("mi-{ix}").into());
    let mut row = menu_item_row(mid, fg);

    let mut left = div().flex().items_center().gap(px(SpacingScale::S2));
    match &item.kind {
        GlMenuItemKind::Checkbox(true) | GlMenuItemKind::Radio(true) => {
            left = left.child(GlIcon::new("check").size(GlIconSize::Px16).color(colors.selected_indicator).build(cx));
        }
        GlMenuItemKind::Checkbox(false) | GlMenuItemKind::Radio(false) => { left = left.child(div().w(px(16.0))); }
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
    if matches!(item.kind, GlMenuItemKind::Submenu(_)) {
        right = right.child(GlIcon::new("chevron-right").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx));
        if !item.disabled {
            let (sub_id, st_p) = (item.id.clone(), path_st.clone());
            row = row.cursor_pointer().hover(move |s| s.bg(colors.item_hover_bg))
                .on_click(move |_, _, cx| st_p.update(cx, |p, cx| { p.push(sub_id.clone()); cx.notify(); }));
        }
    } else if !item.disabled {
        let (cb, close_cb, keep, danger) = (item.on_select.clone(), on_close.clone(), matches!(item.kind, GlMenuItemKind::Checkbox(_)), item.danger);
        row = row.cursor_pointer().hover(move |s| {
            if danger { s.bg(colors.danger_hover_bg).text_color(colors.danger_hover_fg) } else { s.bg(colors.item_hover_bg) }
        }).on_click(move |ev, w, cx| {
            if let Some(cb) = &cb { cb(ev, w, cx); }
            if !keep { close_cb(false, w, cx); }
        });
    }
    row.child(right).into_any_element()
}
