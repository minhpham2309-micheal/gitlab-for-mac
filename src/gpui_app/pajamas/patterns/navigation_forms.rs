//! Navigation sidebar, Form page shell, Filtering bar, Search header, Dashboard recipe,
//! and Notification routing policy patterns.

use std::rc::Rc;

use gpui_kit::{
    component::{grid_layout::GridLayoutState, input::InputState, kbd::Kbd},
    div, px, AnyElement, App, ClickEvent, ElementId, Entity, InteractiveElement as _,
    IntoElement, Keystroke, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedSidebarIcon};
use crate::gpui_app::pajamas::components::{
    push_gl_toast, GlAlert, GlAlertVariant, GlBadge, GlBadgeVariant, GlButton, GlButtonCategory,
    GlButtonSize, GlNavItem, GlSorting, GlToast, GlToastVariant,
};
use crate::gpui_app::pajamas::dashboards::{GlDashboardLayout, GlDashboardTile};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::GlDashboardSkeleton;
use crate::gpui_app::pajamas::search::GlSearchBoxByType;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Collapsible Pajamas Super Sidebar rail pairing `GlAnimatedSidebarIcon` with `GlNavItem` sections.
pub struct SuperSidebarPattern {
    id: ElementId, collapsed: bool, sections: Vec<(SharedString, Vec<GlNavItem>)>, on_toggle_rail: Option<ClickCb>,
}

impl SuperSidebarPattern {
    pub fn new(id: impl Into<ElementId>, collapsed: bool) -> Self {
        Self { id: id.into(), collapsed, sections: Vec::new(), on_toggle_rail: None }
    }
    pub fn section(mut self, title: impl Into<SharedString>, items: Vec<GlNavItem>) -> Self {
        self.sections.push((title.into(), items)); self
    }
    pub fn on_toggle_rail(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle_rail = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let ico = GlAnimatedSidebarIcon::new(
            AnimatedIconProps::new(ElementId::NamedChild(self.id.clone().into(), "sb-ico".into()), !self.collapsed)
                .size(GlIconSize::Px16).color(t.icon_default.hsla()),
        ).render(window, cx);
        let mut toggle = div().id(ElementId::NamedChild(self.id.clone().into(), "sb-tgl".into()))
            .p(px(SpacingScale::S2)).rounded(BorderRadius::Md.px()).cursor_pointer()
            .hover(|s| s.bg(t.bg_strong.hsla())).child(ico);
        if let Some(cb) = self.on_toggle_rail { toggle = toggle.on_click(move |ev, w, cx| cb(ev, w, cx)); }

        let mut rail = div().id(self.id).w(px(if self.collapsed { 52.0 } else { 240.0 })).h_full()
            .bg(t.bg_subtle.hsla()).border_r_1().border_color(t.border_subtle.hsla())
            .p(px(SpacingScale::S2)).flex().flex_col().gap(px(SpacingScale::S3))
            .child(div().flex().items_center().justify_between().child(toggle));

        if !self.collapsed {
            for (title, items) in self.sections {
                let mut sec = div().flex().flex_col().gap(px(2.0)).child(
                    div().px(px(SpacingScale::S3)).py(px(SpacingScale::S1)).text_size(TypeScale::S100.px())
                        .font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_subtle.hsla()).child(title),
                );
                for item in items { sec = sec.child(item.render(window, cx)); }
                rail = rail.child(sec);
            }
        }
        rail.into_any_element()
    }
}

/// Pajamas Form Page Shell (`720px` max reading width, unsaved-changes banner, sticky action bar).
pub struct FormPageShell {
    id: ElementId, title: SharedString, subtitle: Option<SharedString>,
    dirty: bool, body: AnyElement, actions: AnyElement,
}

impl FormPageShell {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, body: impl IntoElement, actions: impl IntoElement) -> Self {
        Self { id: id.into(), title: title.into(), subtitle: None, dirty: false, body: body.into_any_element(), actions: actions.into_any_element() }
    }
    pub fn subtitle(mut self, s: impl Into<SharedString>) -> Self { self.subtitle = Some(s.into()); self }
    pub fn dirty(mut self, d: bool) -> Self { self.dirty = d; self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let mut root = div().id(self.id.clone()).max_w(px(720.0)).w_full().flex().flex_col().gap(px(SpacingScale::S4))
            .child(div().flex().flex_col().gap(px(4.0))
                .child(div().text_size(TypeScale::S600.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(self.title))
                .children(self.subtitle.map(|s| div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(s))));
        if self.dirty {
            root = root.child(
                GlAlert::new(ElementId::NamedChild(self.id.into(), "dirty".into()), "You have unsaved changes. Save or discard before leaving.")
                    .variant(GlAlertVariant::Warning).dismissible(false).render(window, cx),
            );
        }
        root.child(self.body)
            .child(div().pt(px(SpacingScale::S3)).border_t_1().border_color(t.border_subtle.hsla()).flex().items_center().justify_end().gap(px(SpacingScale::S2)).child(self.actions))
            .into_any_element()
    }
}

/// Filtering pattern pairing a filter control, `GlSorting`, active count badge, and `Clear all`.
pub struct FilterBarPattern {
    id: ElementId, search_bar: AnyElement, sorting: Option<GlSorting>,
    active_count: usize, on_clear_all: Option<ClickCb>,
}

impl FilterBarPattern {
    pub fn new(id: impl Into<ElementId>, search_bar: impl IntoElement, active_count: usize) -> Self {
        Self { id: id.into(), search_bar: search_bar.into_any_element(), sorting: None, active_count, on_clear_all: None }
    }
    pub fn sorting(mut self, s: GlSorting) -> Self { self.sorting = Some(s); self }
    pub fn on_clear_all(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_clear_all = Some(Rc::new(f)); self }
    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let mut row = div().id(self.id.clone()).w_full().flex().items_center().gap(px(SpacingScale::S2))
            .child(div().flex_1().min_w_0().child(self.search_bar));
        if self.active_count > 0 {
            row = row.child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), "fc".into())).label(format!("{} active", self.active_count)).variant(GlBadgeVariant::Info).render(cx));
            let mut clr = GlButton::new(ElementId::NamedChild(self.id.into(), "clr".into())).label("Clear all").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
            if let Some(cb) = self.on_clear_all { clr = clr.on_click(move |ev, w, cx| cb(ev, w, cx)); }
            row = row.child(clr.render(cx));
        }
        if let Some(sort) = self.sorting { row = row.child(sort.render(window, cx)); }
        row.into_any_element()
    }
}

/// Unified search header pairing `GlSearchBoxByType`, scope pills, and `⌘K` keycap hint.
pub struct SearchHeaderPattern { id: ElementId, input: Entity<InputState>, scopes: Vec<SharedString>, active_scope: usize }

impl SearchHeaderPattern {
    pub fn new(id: impl Into<ElementId>, input: Entity<InputState>, scopes: Vec<SharedString>, active_scope: usize) -> Self {
        Self { id: id.into(), input, scopes, active_scope }
    }
    pub fn render(self, cx: &App) -> AnyElement {
        let mut pills = div().flex().items_center().gap(px(SpacingScale::S2));
        for (ix, s) in self.scopes.into_iter().enumerate() {
            let v = if ix == self.active_scope { GlBadgeVariant::Info } else { GlBadgeVariant::Neutral };
            pills = pills.child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), format!("sc-{ix}").into())).label(s).variant(v).render(cx));
        }
        div().flex().flex_col().gap(px(SpacingScale::S2)).w_full()
            .child(div().flex().items_center().gap(px(SpacingScale::S2))
                .child(div().flex_1().child(GlSearchBoxByType::new(ElementId::NamedChild(self.id.into(), "inp".into()), self.input).render(cx)))
                .child(Kbd::new(Keystroke::parse("cmd-k").unwrap_or_default())))
            .child(pills).into_any_element()
    }
}

/// Dashboard composition helper connecting `GlDashboardLayout` and `GlDashboardSkeleton`.
pub struct DashboardPattern;
impl DashboardPattern {
    pub fn render(id: impl Into<ElementId>, loading: bool, state: Entity<GridLayoutState>, tiles: Vec<GlDashboardTile>, cx: &App) -> AnyElement {
        if loading { GlDashboardSkeleton::new(id).render(cx) }
        else { GlDashboardLayout::new(id, state, tiles).render(cx) }
    }
}

/// Unified notification routing policy ensuring zero competing toast stacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationRoute { Toast(GlToastVariant), InlineAlert(GlAlertVariant) }

pub struct NotificationRoutingPolicy;
impl NotificationRoutingPolicy {
    pub const fn route(transient: bool, severity: GlToastVariant) -> NotificationRoute {
        if transient { NotificationRoute::Toast(severity) }
        else {
            let av = match severity {
                GlToastVariant::Success => GlAlertVariant::Success,
                GlToastVariant::Warning => GlAlertVariant::Warning,
                GlToastVariant::Danger => GlAlertVariant::Danger,
                GlToastVariant::Default | GlToastVariant::Info => GlAlertVariant::Info,
            };
            NotificationRoute::InlineAlert(av)
        }
    }
    pub fn dispatch_toast(message: impl Into<SharedString>, variant: GlToastVariant, window: &mut Window, cx: &mut App) {
        push_gl_toast(GlToast::new(message).variant(variant), window, cx);
    }
}
