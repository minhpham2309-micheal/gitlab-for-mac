//! Pajamas `GlBreadcrumb` with auto-collapse overflow disclosure and avatar/icon prefixes.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::avatar::{GlAvatar, GlAvatarSize};
use super::link::{GlLink, GlLinkVariant};

type SelectCb = Rc<dyn Fn(&GlBreadcrumbItem, &ClickEvent, &mut Window, &mut App)>;

/// Single item rendered inside [`GlBreadcrumb`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlBreadcrumbItem {
    pub id: SharedString,
    pub text: SharedString,
    pub href: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub avatar_label: Option<SharedString>,
}

impl GlBreadcrumbItem {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self { id: id.into(), text: text.into(), href: None, icon: None, avatar_label: None }
    }
    pub fn href(mut self, href: impl Into<SharedString>) -> Self { self.href = Some(href.into()); self }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn avatar_label(mut self, name: impl Into<SharedString>) -> Self { self.avatar_label = Some(name.into()); self }
}

/// Indices partitioned into leading visible, collapsed overflow, and trailing visible segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreadcrumbPartition {
    pub leading: Vec<usize>,
    pub collapsed: Vec<usize>,
    pub trailing: Vec<usize>,
}

/// Partition breadcrumb items so first and last segments remain visible when exceeding `max_visible`.
pub fn partition_breadcrumb(len: usize, max_visible: usize) -> BreadcrumbPartition {
    let cap = max_visible.max(2);
    if len <= cap {
        return BreadcrumbPartition { leading: (0..len).collect(), collapsed: Vec::new(), trailing: Vec::new() };
    }
    let tail_start = len - (cap - 1).min(len - 1);
    BreadcrumbPartition {
        leading: vec![0],
        collapsed: (1..tail_start).collect(),
        trailing: (tail_start..len).collect(),
    }
}

/// Pajamas breadcrumb trail with automatic middle-item collapse into an ellipsis menu.
pub struct GlBreadcrumb {
    id: ElementId,
    items: Vec<GlBreadcrumbItem>,
    max_visible: usize,
    on_select: Option<SelectCb>,
}

impl GlBreadcrumb {
    pub fn new(id: impl Into<ElementId>, items: Vec<GlBreadcrumbItem>) -> Self {
        Self { id: id.into(), items, max_visible: 4, on_select: None }
    }
    pub fn max_visible(mut self, max: usize) -> Self { self.max_visible = max.max(2); self }
    pub fn on_select(
        mut self,
        f: impl Fn(&GlBreadcrumbItem, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let state_id = ElementId::NamedChild(self.id.clone().into(), "overflow-open".into());
        let menu_state = window.use_keyed_state(state_id, cx, |_, _| false);
        let menu_open = *menu_state.read(cx);
        let part = partition_breadcrumb(self.items.len(), self.max_visible);
        let last_ix = self.items.len().saturating_sub(1);

        let mut row = div()
            .id(self.id.clone())
            .role(Role::Navigation)
            .relative()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(SpacingScale::S2))
            .text_size(TypeScale::S200.px());
        let sep = || div().text_color(t.text_subtle.hsla()).child("/");

        for (pos, &ix) in part.leading.iter().enumerate() {
            if pos > 0 { row = row.child(sep()); }
            row = row.child(render_crumb(&self.id, &self.items[ix], ix == last_ix, &self.on_select, cx));
        }

        if !part.collapsed.is_empty() {
            row = row.child(sep());
            let st_toggle = menu_state.clone();
            let trigger_id = ElementId::NamedChild(self.id.clone().into(), "ellipsis-btn".into());
            let mut slot = div().relative().child(
                div()
                    .id(trigger_id)
                    .px(px(SpacingScale::S2))
                    .py(px(2.0))
                    .rounded(BorderRadius::Md.px())
                    .cursor_pointer()
                    .text_color(t.text_subtle.hsla())
                    .hover(|s| s.bg(t.bg_subtle.hsla()).text_color(t.text_default.hsla()))
                    .child("...")
                    .on_click(move |_, _, cx| {
                        st_toggle.update(cx, |open, cx| { *open = !*open; cx.notify(); });
                    }),
            );
            if menu_open {
                let mut panel = div()
                    .absolute().top_full().left_0().mt(px(4.0)).min_w(px(160.0))
                    .p(px(SpacingScale::S2)).rounded(BorderRadius::Lg.px())
                    .bg(t.bg_overlap.hsla()).border_1().border_color(t.border_default.hsla())
                    .flex().flex_col().gap(px(2.0));
                for &ix in &part.collapsed {
                    let item = self.items[ix].clone();
                    let cb = self.on_select.clone();
                    let st_close = menu_state.clone();
                    let rid = ElementId::NamedChild(self.id.clone().into(), format!("ov-{ix}").into());
                    panel = panel.child(
                        div()
                            .id(rid).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
                            .rounded(BorderRadius::Md.px()).cursor_pointer()
                            .text_color(t.text_default.hsla()).hover(|s| s.bg(t.bg_subtle.hsla()))
                            .child(item.text.clone())
                            .on_click(move |ev, w, cx| {
                                st_close.update(cx, |open, cx| { *open = false; cx.notify(); });
                                if let Some(cb) = &cb { cb(&item, ev, w, cx); }
                            }),
                    );
                }
                slot = slot.child(panel);
            }
            row = row.child(slot);
        }

        for &ix in &part.trailing {
            row = row.child(sep());
            row = row.child(render_crumb(&self.id, &self.items[ix], ix == last_ix, &self.on_select, cx));
        }
        row.into_any_element()
    }
}

fn render_crumb(
    root_id: &ElementId,
    item: &GlBreadcrumbItem,
    is_last: bool,
    on_select: &Option<SelectCb>,
    cx: &mut App,
) -> AnyElement {
    let t = cx.pajamas();
    let mut wrap = div().flex().items_center().gap(px(SpacingScale::S2));
    if let Some(av) = &item.avatar_label {
        wrap = wrap.child(GlAvatar::new(av.clone()).size(GlAvatarSize::Px16).render(None, cx));
    } else if let Some(icon) = &item.icon {
        wrap = wrap.child(GlIcon::new(icon.clone()).size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx));
    }
    if is_last {
        return wrap
            .font_weight(FontWeightToken::Bold.weight())
            .text_color(t.text_default.hsla())
            .child(item.text.clone())
            .into_any_element();
    }
    let cid = ElementId::NamedChild(root_id.clone().into(), item.id.clone());
    let mut link = GlLink::new(cid, item.text.clone()).variant(GlLinkVariant::Meta);
    if let Some(href) = &item.href { link = link.href(href.clone()); }
    if let Some(cb) = on_select.clone() {
        let item_clone = item.clone();
        link = link.on_activate(move |ev, w, cx| cb(&item_clone, ev, w, cx));
    }
    wrap.child(link.render(cx)).into_any_element()
}
