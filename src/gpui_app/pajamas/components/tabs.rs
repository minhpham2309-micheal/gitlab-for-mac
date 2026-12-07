//! Pajamas `GlTabs`, `GlTab`, and `GlScrollableTabs` with `200ms OutCubic` indicator & arrow keys.

use std::rc::Rc;

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    div, prelude::FluentBuilder as _, px, AnyElement, App, ElementId, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::badge::{GlBadge, GlBadgeVariant};

type TabSelectCb = Rc<dyn Fn(usize, &SharedString, &mut Window, &mut App)>;

/// Single tab definition inside [`GlTabs`] or [`GlScrollableTabs`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlTab {
    pub id: SharedString,
    pub label: SharedString,
    pub badge: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub disabled: bool,
}

impl GlTab {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { id: id.into(), label: label.into(), badge: None, icon: None, disabled: false }
    }
    pub fn badge(mut self, count: impl Into<SharedString>) -> Self { self.badge = Some(count.into()); self }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
}

/// Roving keyboard focus computation for `Left` / `Right` / `Home` / `End`, skipping disabled tabs.
pub fn next_tab_index(tabs: &[GlTab], current: usize, key: &str) -> Option<usize> {
    if tabs.is_empty() { return None; }
    let len = tabs.len();
    match key {
        "right" | "arrowright" => (1..=len).map(|s| (current + s) % len).find(|&i| !tabs[i].disabled),
        "left" | "arrowleft" => (1..=len).map(|s| (current + len - s) % len).find(|&i| !tabs[i].disabled),
        "home" => (0..len).find(|&i| !tabs[i].disabled),
        "end" => (0..len).rev().find(|&i| !tabs[i].disabled),
        _ => None,
    }
}

/// Pajamas horizontal tabs bar with `200ms OutCubic` active indicator and keyboard navigation.
pub struct GlTabs {
    id: ElementId,
    tabs: Vec<GlTab>,
    active_index: usize,
    actions: Option<AnyElement>,
    panel: Option<AnyElement>,
    motion_ctx: MotionContext,
    on_select: Option<TabSelectCb>,
}

impl GlTabs {
    pub fn new(id: impl Into<ElementId>, tabs: Vec<GlTab>, active_index: usize) -> Self {
        Self { id: id.into(), tabs, active_index, actions: None, panel: None, motion_ctx: MotionContext::default(), on_select: None }
    }
    pub fn actions(mut self, el: impl IntoElement) -> Self { self.actions = Some(el.into_any_element()); self }
    pub fn panel(mut self, el: impl IntoElement) -> Self { self.panel = Some(el.into_any_element()); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext { reduce_motion_override: r }; self
    }
    pub fn on_select(mut self, f: impl Fn(usize, &SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f)); self
    }

    fn render_strip(&self, scroll: Option<&ScrollHandle>, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let active_ix = self.active_index.min(self.tabs.len().saturating_sub(1));
        let tabs_for_keys = self.tabs.clone();
        let on_sel_keys = self.on_select.clone();

        let mut bar = div()
            .id(ElementId::NamedChild(self.id.clone().into(), "tablist".into()))
            .role(Role::TabList)
            .flex().items_center().gap(px(SpacingScale::S1))
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if let Some(nx) = next_tab_index(&tabs_for_keys, active_ix, &ev.keystroke.key.to_ascii_lowercase()) {
                    if let Some(cb) = &on_sel_keys { cb(nx, &tabs_for_keys[nx].id, w, cx); }
                    cx.stop_propagation();
                }
            });
        if let Some(handle) = scroll { bar = bar.overflow_x_scroll().track_scroll(handle); }

        for (ix, tab) in self.tabs.iter().enumerate() {
            let selected = ix == active_ix;
            let tid = ElementId::NamedChild(self.id.clone().into(), format!("tab-{ix}").into());
            let target = if selected { 1.0_f32 } else { 0.0_f32 };
            let ind_p = if self.motion_ctx.is_reduced(cx) {
                target
            } else {
                let pol = Transition::new(DurationToken::Medium.duration())
                    .easing(PajamasEasing::OutCubic.to_gpui_easing())
                    .reduced_motion(ReducedMotion::Finish);
                transition(ElementId::NamedChild(tid.clone().into(), "ind".into()), target, pol, window, cx)
            };

            let fg = if tab.disabled { t.text_disabled } else if selected { t.text_strong } else { t.text_subtle };
            let mut btn = div()
                .id(tid.clone()).role(Role::Tab).aria_selected(selected).relative()
                .flex().items_center().flex_shrink_0().gap(px(SpacingScale::S2_5))
                .px(px(SpacingScale::S4)).py(px(10.0)).text_size(TypeScale::S300.px())
                .text_color(fg.hsla())
                .when(selected, |d| d.font_weight(FontWeightToken::Semibold.weight()));

            if let Some(icon) = &tab.icon {
                btn = btn.child(GlIcon::new(icon.clone()).size(GlIconSize::Px16).build(cx));
            }
            btn = btn.child(tab.label.clone());
            if let Some(badge) = &tab.badge {
                let bid = ElementId::NamedChild(tid.into(), "b".into());
                btn = btn.child(GlBadge::new(bid).label(badge.clone()).variant(GlBadgeVariant::Neutral).render(cx));
            }
            if ind_p > 0.01 {
                btn = btn.child(
                    div().absolute().left_0().right_0().bottom_0().h(px(2.0)).bg(t.tab_indicator.hsla()).opacity(ind_p),
                );
            }
            if !tab.disabled {
                let on_sel = self.on_select.clone();
                let tab_id = tab.id.clone();
                btn = btn
                    .cursor_pointer()
                    .hover(move |s| s.text_color(t.text_strong.hsla()))
                    .on_click(move |_, w, cx| if let Some(cb) = &on_sel { cb(ix, &tab_id, w, cx); });
            }
            bar = bar.child(btn);
        }
        bar.into_any_element()
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let strip = self.render_strip(None, window, cx);
        let header = div()
            .w_full().border_b_1().border_color(t.border_default.hsla())
            .flex().items_end().justify_between().gap(px(SpacingScale::S3))
            .child(div().flex_1().min_w_0().overflow_x_hidden().child(strip))
            .children(self.actions.map(|a| div().pb(px(6.0)).flex_shrink_0().child(a)));
        let mut wrap = div().id(self.id).flex().flex_col().w_full().child(header);
        if let Some(panel) = self.panel { wrap = wrap.child(div().pt(px(SpacingScale::S4)).child(panel)); }
        wrap.into_any_element()
    }
}

/// Horizontal scrollable Pajamas tabs with left/right scroll buttons and edge affordance.
pub struct GlScrollableTabs {
    tabs: GlTabs,
}

impl GlScrollableTabs {
    pub fn new(id: impl Into<ElementId>, tabs: Vec<GlTab>, active_index: usize) -> Self {
        Self { tabs: GlTabs::new(id, tabs, active_index) }
    }
    pub fn panel(mut self, el: impl IntoElement) -> Self { self.tabs = self.tabs.panel(el); self }
    pub fn on_select(
        mut self,
        f: impl Fn(usize, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.tabs = self.tabs.on_select(f);
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let hid = ElementId::NamedChild(self.tabs.id.clone().into(), "scroll-handle".into());
        let handle = window.use_keyed_state(hid, cx, |_, _| ScrollHandle::new()).read(cx).clone();
        let strip = self.tabs.render_strip(Some(&handle), window, cx);
        let nav = |suffix: &'static str, icon: &'static str, delta: f32, h: ScrollHandle| {
            let bid = ElementId::NamedChild(self.tabs.id.clone().into(), suffix.into());
            div()
                .id(bid).p(px(SpacingScale::S2)).rounded(BorderRadius::Md.px())
                .cursor_pointer().hover(move |s| s.bg(t.bg_subtle.hsla()))
                .child(GlIcon::new(icon).size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx))
                .on_click(move |_, _, _| { let mut o = h.offset(); o.x += px(delta); h.set_offset(o); })
        };
        let header = div()
            .flex().items_center().w_full().gap(px(SpacingScale::S1))
            .border_b_1().border_color(t.border_default.hsla())
            .child(nav("scroll-left", "chevron-left", 120.0, handle.clone()))
            .child(div().flex_1().min_w_0().child(strip))
            .child(nav("scroll-right", "chevron-right", -120.0, handle));
        let mut wrap = div().id(self.tabs.id).flex().flex_col().w_full().child(header);
        if let Some(panel) = self.tabs.panel { wrap = wrap.child(div().pt(px(SpacingScale::S4)).child(panel)); }
        wrap.into_any_element()
    }
}
