//! Pajamas `GlDisclosureDropdown`, `GlDisclosureDropdownGroup`, and `GlDisclosureDropdownItem`.

use std::rc::Rc;

use gpui_kit::{
    base::Align, div, px, AnyElement, App, ClickEvent, ElementId, FocusHandle,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::a11y::{RovingFocusGroup, RovingMove, RovingOrientation};
use crate::gpui_app::pajamas::components::{GlBadge, GlBadgeVariant};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;
use crate::gpui_app::safe_url::safe_open_url;

use super::base_dropdown::GlBaseDropdown;
use super::dropdown_colors::{
    menu_divider, menu_item_row, menu_slot_box, scroll_scrim, section_header, GlDropdownColors,
    GlDropdownWidth,
};

type ActionCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type OpenCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type SlotBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Action behavior for a [`GlDisclosureDropdownItem`].
#[derive(Clone)]
pub enum GlDisclosureItemKind { Action(ActionCb), Link(SharedString), Custom(SlotBuilder) }

/// Single action, link, or custom slot item inside [`GlDisclosureDropdownGroup`].
#[derive(Clone)]
pub struct GlDisclosureDropdownItem {
    pub id: SharedString,
    pub text: SharedString,
    pub secondary_text: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub badge: Option<SharedString>,
    pub danger: bool,
    pub disabled: bool,
    pub kind: GlDisclosureItemKind,
}

impl GlDisclosureDropdownItem {
    fn with_kind(id: impl Into<SharedString>, text: impl Into<SharedString>, kind: GlDisclosureItemKind) -> Self {
        Self { id: id.into(), text: text.into(), secondary_text: None, icon: None, badge: None, danger: false, disabled: false, kind }
    }
    pub fn action(id: impl Into<SharedString>, text: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Self::with_kind(id, text, GlDisclosureItemKind::Action(Rc::new(f)))
    }
    pub fn link(id: impl Into<SharedString>, text: impl Into<SharedString>, href: impl Into<SharedString>) -> Self {
        Self::with_kind(id, text, GlDisclosureItemKind::Link(href.into()))
    }
    pub fn custom(id: impl Into<SharedString>, build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        Self::with_kind(id, SharedString::default(), GlDisclosureItemKind::Custom(Rc::new(build)))
    }
    pub fn secondary_text(mut self, s: impl Into<SharedString>) -> Self { self.secondary_text = Some(s.into()); self }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn badge(mut self, b: impl Into<SharedString>) -> Self { self.badge = Some(b.into()); self }
    pub fn danger(mut self, d: bool) -> Self { self.danger = d; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
}

/// Grouped section of disclosure dropdown items with optional heading and top border divider.
#[derive(Clone)]
pub struct GlDisclosureDropdownGroup {
    pub name: Option<SharedString>,
    pub bordered: bool,
    pub items: Vec<GlDisclosureDropdownItem>,
}

impl GlDisclosureDropdownGroup {
    pub fn new(items: Vec<GlDisclosureDropdownItem>) -> Self { Self { name: None, bordered: false, items } }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self { self.name = Some(name.into()); self }
    pub fn bordered(mut self, bordered: bool) -> Self { self.bordered = bordered; self }
}

/// Pajamas disclosure menu for grouped actions and safe links with keyboard nav & scroll scrims.
pub struct GlDisclosureDropdown {
    id: ElementId,
    open: bool,
    toggle_text: SharedString,
    custom_trigger: Option<AnyElement>,
    icon_only: Option<SharedString>,
    groups: Vec<GlDisclosureDropdownGroup>,
    width: GlDropdownWidth,
    align: Align,
    disabled: bool,
    header: Option<SlotBuilder>,
    footer: Option<SlotBuilder>,
    focus_handle: Option<FocusHandle>,
    on_open_change: Option<OpenCb>,
}

impl GlDisclosureDropdown {
    pub fn new(id: impl Into<ElementId>, open: bool, toggle_text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), open, toggle_text: toggle_text.into(), custom_trigger: None,
            icon_only: None, groups: Vec::new(), width: GlDropdownWidth::Md, align: Align::Start,
            disabled: false, header: None, footer: None, focus_handle: None, on_open_change: None,
        }
    }
    pub fn trigger_element(mut self, el: impl IntoElement) -> Self { self.custom_trigger = Some(el.into_any_element()); self }
    pub fn icon_only(mut self, icon: impl Into<SharedString>) -> Self { self.icon_only = Some(icon.into()); self }
    pub fn group(mut self, g: GlDisclosureDropdownGroup) -> Self { self.groups.push(g); self }
    pub fn groups(mut self, gs: Vec<GlDisclosureDropdownGroup>) -> Self { self.groups = gs; self }
    pub fn width(mut self, w: GlDropdownWidth) -> Self { self.width = w; self }
    pub fn align(mut self, a: Align) -> Self { self.align = a; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn track_focus(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn header(mut self, f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self { self.header = Some(Rc::new(f)); self }
    pub fn footer(mut self, f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self { self.footer = Some(Rc::new(f)); self }
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self { self.on_open_change = Some(Rc::new(f)); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (groups, header, footer, root_id) = (self.groups, self.header, self.footer, self.id.clone());
        let hi_st = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "disc-hi".into()), cx, |_, _| Option::<usize>::None,
        );
        let (ext_open, hi_reset) = (self.on_open_change, hi_st.clone());
        let on_close: OpenCb = Rc::new(move |open, w, cx| {
            if !open { hi_reset.update(cx, |s, _| *s = None); }
            if let Some(cb) = &ext_open { cb(open, w, cx); }
        });
        let flat_key: Vec<(bool, GlDisclosureItemKind)> = groups.iter().flat_map(|g| &g.items)
            .map(|i| (i.disabled || matches!(i.kind, GlDisclosureItemKind::Custom(_)), i.kind.clone())).collect();
        let (hi_key, close_key) = (hi_st.clone(), on_close.clone());

        let mut base = GlBaseDropdown::new(self.id, self.open, self.toggle_text)
            .width(self.width).align(self.align).disabled(self.disabled)
            .on_open_change({ let c = on_close.clone(); move |o, w, cx| c(o, w, cx) })
            .on_panel_key_down(move |ev: &KeyDownEvent, w, cx| {
                handle_disclosure_key(ev, &hi_key, &flat_key, &close_key, w, cx);
            });
        if let Some(el) = self.custom_trigger {
            base = base.trigger_element(el);
        } else if let Some(icon) = self.icon_only {
            let t = cx.pajamas();
            base = base.trigger_element(
                div().size(px(32.0)).rounded(BorderRadius::Lg.px()).flex().items_center().justify_center()
                    .hover(move |s| s.bg(t.bg_subtle.hsla()))
                    .child(GlIcon::new(icon).size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx)),
            );
        }
        if let Some(fh) = self.focus_handle { base = base.track_focus(fh); }

        base.panel(move |window, cx| {
            let colors = GlDropdownColors::resolve(cx.pajamas_is_dark());
            let hi = *hi_st.read(cx);
            let mut col = div().flex().flex_col();
            if let Some(h) = &header { col = col.child(menu_slot_box(false, colors.divider).child(h(window, cx))); }
            let scrollable = groups.iter().map(|g| g.items.len()).sum::<usize>() > 8;
            if scrollable { col = col.child(scroll_scrim(true, colors.divider)); }
            let mut list = div().id(ElementId::NamedChild(root_id.clone().into(), "disc-list".into()))
                .flex().flex_col().py(px(SpacingScale::S2)).max_h(px(312.0)).overflow_y_scroll();
            let mut flat_ix = 0usize;
            for (gix, group) in groups.iter().enumerate() {
                if gix > 0 && group.bordered { list = list.child(menu_divider(colors.divider)); }
                if let Some(name) = &group.name { list = list.child(section_header(name.clone(), colors.header_text)); }
                let has_sibling_icons = group.items.iter().any(|i| i.icon.is_some());
                for (iix, item) in group.items.iter().enumerate() {
                    let is_hi = hi == Some(flat_ix);
                    flat_ix += 1;
                    let iid = ElementId::NamedChild(root_id.clone().into(), format!("g{gix}-i{iix}").into());
                    list = list.child(render_disclosure_item(iid, item, (is_hi, has_sibling_icons), colors, &on_close, window, cx));
                }
            }
            col = col.child(list);
            if scrollable { col = col.child(scroll_scrim(false, colors.divider)); }
            if let Some(f) = &footer { col = col.child(menu_slot_box(true, colors.divider).child(f(window, cx))); }
            col.into_any_element()
        }).render(window, cx)
    }
}

fn handle_disclosure_key(
    ev: &KeyDownEvent, hi_key: &gpui_kit::Entity<Option<usize>>,
    flat: &[(bool, GlDisclosureItemKind)], close_cb: &OpenCb, window: &mut Window, cx: &mut App,
) {
    let m = &ev.keystroke.modifiers;
    if m.platform || m.control || m.alt { return; }
    let roving = RovingFocusGroup::new(RovingOrientation::Vertical);
    if let Some(mut mv) = roving.move_for_key(ev) {
        let cur = match *hi_key.read(cx) {
            Some(idx) => idx,
            None => {
                if mv == RovingMove::Next { mv = RovingMove::First; }
                else if mv == RovingMove::Prev { mv = RovingMove::Last; }
                0
            }
        };
        if let Some(next) = roving.next_index(cur, flat.len(), mv, |i| flat[i].0) {
            hi_key.update(cx, |s, cx| { *s = Some(next); cx.notify(); });
        }
        cx.stop_propagation();
    } else if matches!(ev.keystroke.key.as_str(), "enter" | "space")
        && let Some(idx) = *hi_key.read(cx)
        && let Some((dis, kind)) = flat.get(idx)
        && !dis
    {
        invoke_item_kind(kind, &ClickEvent::default(), window, cx);
        close_cb(false, window, cx);
        cx.stop_propagation();
    }
}

fn invoke_item_kind(kind: &GlDisclosureItemKind, ev: &ClickEvent, window: &mut Window, cx: &mut App) {
    match kind {
        GlDisclosureItemKind::Action(cb) => cb(ev, window, cx),
        GlDisclosureItemKind::Link(href) => { let _ = safe_open_url(href); }
        GlDisclosureItemKind::Custom(_) => {}
    }
}

fn render_disclosure_item(
    iid: ElementId, item: &GlDisclosureDropdownItem, (is_hi, has_sibling_icons): (bool, bool),
    colors: GlDropdownColors, on_close: &OpenCb, window: &mut Window, cx: &mut App,
) -> AnyElement {
    if let GlDisclosureItemKind::Custom(ref build) = item.kind { return build(window, cx); }
    let t = cx.pajamas();
    let fg = colors.item_fg(item.disabled, item.danger);
    let mut row = menu_item_row(iid.clone(), fg);
    if is_hi && !item.disabled { row = row.bg(colors.item_focus_bg); }
    let mut left = div().flex().items_center().gap(px(SpacingScale::S3)).min_w_0();
    if let Some(ic) = &item.icon { left = left.child(GlIcon::new(ic.clone()).size(GlIconSize::Px16).color(fg).build(cx)); }
    else if has_sibling_icons { left = left.child(div().w(px(16.0)).flex_shrink_0()); }
    let mut texts = div().flex().flex_col().min_w_0().child(item.text.clone());
    if let Some(sub) = &item.secondary_text {
        texts = texts.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(sub.clone()));
    }
    row = row.child(left.child(texts));
    if let Some(b) = &item.badge {
        row = row.child(GlBadge::new(ElementId::NamedChild(iid.into(), "b".into())).label(b.clone()).variant(GlBadgeVariant::Neutral).render(cx));
    }
    if !item.disabled {
        let (kind, close_cb, danger) = (item.kind.clone(), on_close.clone(), item.danger);
        row = row.cursor_pointer().hover(move |s| {
            if danger { s.bg(colors.danger_hover_bg).text_color(colors.danger_hover_fg) } else { s.bg(colors.item_hover_bg) }
        }).on_click(move |ev, w, cx| {
            invoke_item_kind(&kind, ev, w, cx);
            close_cb(false, w, cx);
        });
    }
    row.into_any_element()
}
