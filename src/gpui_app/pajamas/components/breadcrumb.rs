//! Pajamas `GlBreadcrumb` with non-wrapping `/` separators, `sm`/`md` sizing, `ellipsis_h` overflow,
//! and rectangular avatar/icon prefixes.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _,
};

use super::avatar::{GlAvatar, GlAvatarShape, GlAvatarSize};
use super::breadcrumb_overflow::{partition_breadcrumb, render_overflow_disclosure, SelectCb};
use super::child_id;
use super::link::{GlLink, GlLinkVariant};

/// Pajamas breadcrumb size tiers (`Sm` 12px/24px height, `Md` 14px/32px height).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlBreadcrumbSize { #[default] Sm, Md }

impl GlBreadcrumbSize {
    pub const fn font_size(self) -> TypeScale {
        match self { Self::Sm => TypeScale::S100, Self::Md => TypeScale::S300 }
    }
    pub const fn height_px(self) -> f32 {
        match self { Self::Sm => 24.0, Self::Md => 32.0 }
    }
}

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

/// Pajamas breadcrumb trail with automatic middle-item collapse into an `ellipsis_h` menu.
pub struct GlBreadcrumb {
    id: ElementId,
    items: Vec<GlBreadcrumbItem>,
    max_visible: usize,
    size: GlBreadcrumbSize,
    preserve_item_ids: bool,
    on_select: Option<SelectCb>,
}

impl GlBreadcrumb {
    pub fn new(id: impl Into<ElementId>, items: Vec<GlBreadcrumbItem>) -> Self {
        Self { id: id.into(), items, max_visible: 4, size: GlBreadcrumbSize::Sm, preserve_item_ids: false, on_select: None }
    }
    pub fn max_visible(mut self, max: usize) -> Self { self.max_visible = max.max(2); self }
    pub fn size(mut self, size: GlBreadcrumbSize) -> Self { self.size = size; self }
    pub fn preserve_item_ids(mut self, preserve: bool) -> Self { self.preserve_item_ids = preserve; self }
    pub fn on_select(
        mut self,
        f: impl Fn(&GlBreadcrumbItem, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let sep_color = require_token_color(token_keys::BREADCRUMB_SEPARATOR_COLOR, dark);
        let menu_state = window.use_keyed_state(child_id(&self.id, "overflow-open"), cx, |_, _| false);
        let part = partition_breadcrumb(self.items.len(), self.max_visible);
        let last_ix = self.items.len().saturating_sub(1);

        let mut row = div()
            .id(self.id.clone())
            .role(Role::Navigation)
            .aria_label("Breadcrumb")
            .relative()
            .min_w_0()
            .max_w_full()
            .overflow_hidden()
            .flex()
            .items_center()
            .flex_nowrap()
            .text_size(self.size.font_size().px());
        let sep = || {
            div()
                .flex_shrink_0()
                .px(px(SpacingScale::S3))
                .text_color(sep_color)
                .child("/")
        };

        for (pos, &ix) in part.leading.iter().enumerate() {
            if pos > 0 { row = row.child(sep()); }
            row = row.child(render_crumb(&self.id, &self.items[ix], ix == last_ix, self.size, self.preserve_item_ids, &self.on_select, window, cx));
        }

        if !part.collapsed.is_empty() {
            if !part.leading.is_empty() { row = row.child(sep()); }
            row = row.child(render_overflow_disclosure(
                &self.id, &self.items, &part.collapsed, &menu_state, &self.on_select, window, cx,
            ));
        }

        for &ix in &part.trailing {
            row = row.child(sep());
            row = row.child(render_crumb(&self.id, &self.items[ix], ix == last_ix, self.size, self.preserve_item_ids, &self.on_select, window, cx));
        }
        row.into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_crumb(
    root_id: &ElementId,
    item: &GlBreadcrumbItem,
    is_last: bool,
    size: GlBreadcrumbSize,
    preserve_item_ids: bool,
    on_select: &Option<SelectCb>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let t = cx.pajamas();
    let interactive = !is_last || item.href.is_some() || on_select.is_some();
    let wrap_id = if !interactive && preserve_item_ids {
        ElementId::Name(item.id.clone())
    } else {
        child_id(root_id, format!("crumb-{}", item.id))
    };
    let mut wrap = div()
        .id(wrap_id)
        .h(px(size.height_px()))
        .flex()
        .items_center()
        .gap(px(SpacingScale::S2));
    wrap = if is_last { wrap.min_w_0().overflow_hidden() } else { wrap.flex_shrink_0() };
    if let Some(av) = &item.avatar_label {
        wrap = wrap.child(
            GlAvatar::new(av.clone()).size(GlAvatarSize::Px16).shape(GlAvatarShape::Rect).render(None, cx),
        );
    } else if let Some(icon) = &item.icon {
        wrap = wrap.child(GlIcon::new(icon.clone()).size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx));
    }

    if is_last {
        wrap = wrap
            .font_weight(FontWeightToken::Bold.weight())
            .text_color(t.text_default.hsla());
    }
    if !interactive {
        if is_last { wrap = wrap.aria_selected(true); }
        let lbl = div().min_w_0().truncate().child(item.text.clone());
        let el = wrap.child(if is_last { lbl } else { lbl.max_w(px(128.0)) });
        return if preserve_item_ids { el.test_support().into_any_element() } else { el.into_any_element() };
    }

    let variant = if is_last { GlLinkVariant::Unstyled } else { GlLinkVariant::Meta };
    let mut link = GlLink::new(child_id(root_id, item.id.clone()), item.text.clone()).variant(variant);
    if let Some(href) = &item.href { link = link.href(href.clone()); }
    if let Some(cb) = on_select.clone() {
        let item_clone = item.clone();
        link = link.on_activate(move |ev, w, cx| cb(&item_clone, ev, w, cx));
    }
    let link_el = link.render_focusable(window, cx);
    let link_wrap = if preserve_item_ids {
        let mut lw = div().id(ElementId::Name(item.id.clone())).min_w_0().overflow_hidden().child(link_el);
        if is_last { lw = lw.aria_selected(true).hover(|s| s.underline()); } else { lw = lw.max_w(px(128.0)); }
        lw.test_support().into_any_element()
    } else {
        let mut lw = div().id(child_id(root_id, format!("lw-{}", item.id))).min_w_0().overflow_hidden().child(link_el);
        if is_last { lw = lw.aria_selected(true).hover(|s| s.underline()); } else { lw = lw.max_w(px(128.0)); }
        lw.into_any_element()
    };
    wrap.child(link_wrap).into_any_element()
}
