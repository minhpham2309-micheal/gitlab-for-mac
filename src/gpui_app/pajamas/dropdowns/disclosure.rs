//! Pajamas `GlDisclosureDropdown`, `GlDisclosureDropdownGroup`, and `GlDisclosureDropdownItem`.

use std::rc::Rc;

use gpui_kit::{
    base::Align, div, px, AnyElement, App, ClickEvent, ElementId, FocusHandle,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{GlBadge, GlBadgeVariant};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;
use crate::gpui_app::safe_url::safe_open_url;

use super::base_dropdown::{GlBaseDropdown, GlDropdownColors, GlDropdownWidth};

type ActionCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type OpenCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type SlotBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Action behavior for a [`GlDisclosureDropdownItem`].
#[derive(Clone)]
pub enum GlDisclosureItemKind {
    Action(ActionCb),
    /// External URL opened exclusively via `safe_open_url`.
    Link(SharedString),
    Custom(SlotBuilder),
}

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
    pub fn action(
        id: impl Into<SharedString>, text: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(), text: text.into(), secondary_text: None, icon: None, badge: None,
            danger: false, disabled: false, kind: GlDisclosureItemKind::Action(Rc::new(f)),
        }
    }
    pub fn link(id: impl Into<SharedString>, text: impl Into<SharedString>, href: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), text: text.into(), secondary_text: None, icon: None, badge: None,
            danger: false, disabled: false, kind: GlDisclosureItemKind::Link(href.into()),
        }
    }
    pub fn custom(id: impl Into<SharedString>, build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        Self {
            id: id.into(), text: SharedString::default(), secondary_text: None, icon: None,
            badge: None, danger: false, disabled: false, kind: GlDisclosureItemKind::Custom(Rc::new(build)),
        }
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

/// Pajamas disclosure menu for grouped actions and safe links.
pub struct GlDisclosureDropdown {
    id: ElementId,
    open: bool,
    toggle_text: SharedString,
    custom_trigger: Option<AnyElement>,
    icon_only: Option<SharedString>,
    groups: Vec<GlDisclosureDropdownGroup>,
    width: GlDropdownWidth,
    align: Align,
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
            header: None, footer: None, focus_handle: None, on_open_change: None,
        }
    }
    pub fn trigger_element(mut self, el: impl IntoElement) -> Self { self.custom_trigger = Some(el.into_any_element()); self }
    pub fn icon_only(mut self, icon: impl Into<SharedString>) -> Self { self.icon_only = Some(icon.into()); self }
    pub fn group(mut self, g: GlDisclosureDropdownGroup) -> Self { self.groups.push(g); self }
    pub fn groups(mut self, gs: Vec<GlDisclosureDropdownGroup>) -> Self { self.groups = gs; self }
    pub fn width(mut self, w: GlDropdownWidth) -> Self { self.width = w; self }
    pub fn align(mut self, a: Align) -> Self { self.align = a; self }
    pub fn track_focus(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn header(mut self, f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.header = Some(Rc::new(f)); self
    }
    pub fn footer(mut self, f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.footer = Some(Rc::new(f)); self
    }
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (groups, header, footer) = (self.groups, self.header, self.footer);
        let (on_close, root_id) = (self.on_open_change.clone(), self.id.clone());
        let mut base = GlBaseDropdown::new(self.id, self.open, self.toggle_text).width(self.width).align(self.align);
        if let Some(el) = self.custom_trigger {
            base = base.trigger_element(el);
        } else if let Some(icon) = self.icon_only {
            let t = cx.pajamas();
            let trig = div().size(px(32.0)).rounded(BorderRadius::Md.px()).flex().items_center().justify_center()
                .hover(move |s| s.bg(t.bg_subtle.hsla()))
                .child(GlIcon::new(icon).size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx));
            base = base.trigger_element(trig);
        }
        if let Some(fh) = self.focus_handle { base = base.track_focus(fh); }
        if let Some(cb) = self.on_open_change { base = base.on_open_change(move |o, w, cx| cb(o, w, cx)); }

        base.panel(move |window, cx| {
            let colors = GlDropdownColors::resolve(cx.pajamas_is_dark());
            let t = cx.pajamas();
            let mut col = div().flex().flex_col().py(px(SpacingScale::S2));
            if let Some(h) = &header {
                col = col.child(div().px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).border_b_1().border_color(colors.divider).child(h(window, cx)));
            }
            for (gix, group) in groups.iter().enumerate() {
                if gix > 0 && group.bordered { col = col.child(div().h(px(1.0)).my(px(SpacingScale::S1)).bg(colors.divider)); }
                if let Some(name) = &group.name {
                    col = col.child(
                        div().px(px(SpacingScale::S3)).py(px(SpacingScale::S1)).text_size(TypeScale::S100.px())
                            .font_weight(FontWeightToken::Semibold.weight()).text_color(colors.header_text).child(name.clone()),
                    );
                }
                for (iix, item) in group.items.iter().enumerate() {
                    if let GlDisclosureItemKind::Custom(ref build) = item.kind { col = col.child(build(window, cx)); continue; }
                    let iid = ElementId::NamedChild(root_id.clone().into(), format!("g{gix}-i{iix}").into());
                    let fg = if item.disabled { t.text_disabled.hsla() } else if item.danger { t.text_danger.hsla() } else { colors.item_text };
                    let mut row = div()
                        .id(iid.clone()).mx(px(SpacingScale::S1)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
                        .rounded(BorderRadius::Md.px()).flex().items_center().justify_between().gap(px(SpacingScale::S2))
                        .text_size(TypeScale::S300.px()).text_color(fg);
                    let mut left = div().flex().items_center().gap(px(SpacingScale::S2)).min_w_0();
                    if let Some(ic) = &item.icon { left = left.child(GlIcon::new(ic.clone()).size(GlIconSize::Px16).color(fg).build(cx)); }
                    let mut texts = div().flex().flex_col().min_w_0().child(item.text.clone());
                    if let Some(sub) = &item.secondary_text {
                        texts = texts.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(sub.clone()));
                    }
                    row = row.child(left.child(texts));
                    if let Some(b) = &item.badge {
                        row = row.child(GlBadge::new(ElementId::NamedChild(iid.into(), "b".into())).label(b.clone()).variant(GlBadgeVariant::Neutral).render(cx));
                    }
                    if !item.disabled {
                        let (kind, close_cb) = (item.kind.clone(), on_close.clone());
                        row = row.cursor_pointer().hover(move |s| s.bg(colors.item_hover_bg)).on_click(move |ev, w, cx| {
                            match &kind {
                                GlDisclosureItemKind::Action(cb) => cb(ev, w, cx),
                                GlDisclosureItemKind::Link(href) => { let _ = safe_open_url(href); }
                                GlDisclosureItemKind::Custom(_) => {}
                            }
                            if let Some(cb) = &close_cb { cb(false, w, cx); }
                        });
                    }
                    col = col.child(row);
                }
            }
            if let Some(f) = &footer {
                col = col.child(div().px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).border_t_1().border_color(colors.divider).child(f(window, cx)));
            }
            col.into_any_element()
        })
        .render(window, cx)
    }
}
