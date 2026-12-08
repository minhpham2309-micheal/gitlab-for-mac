//! Pajamas `GlTabs` and `GlTab` with `200ms OutCubic` indicator, `FocusRing`, and roving arrow keys.

use std::rc::Rc;

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    div, prelude::FluentBuilder as _, px, transparent_black, AnyElement, App, ElementId,
    FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::badge::{GlBadge, GlBadgeVariant};
use super::{child_id, keyed_focus_handle};

type TabSelectCb = Rc<dyn Fn(usize, &SharedString, &mut Window, &mut App)>;

/// Single tab definition inside [`GlTabs`] or [`super::GlScrollableTabs`].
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

/// Pajamas horizontal tabs bar with `16px` (`gl-py-5`) padding, `2px` hover/active bar, and keyboard nav.
pub struct GlTabs {
    id: ElementId,
    tabs: Vec<GlTab>,
    active_index: usize,
    justified: bool,
    actions: Option<AnyElement>,
    panel: Option<AnyElement>,
    motion_ctx: MotionContext,
    on_select: Option<TabSelectCb>,
}

impl GlTabs {
    pub fn new(id: impl Into<ElementId>, tabs: Vec<GlTab>, active_index: usize) -> Self {
        Self {
            id: id.into(), tabs, active_index, justified: false,
            actions: None, panel: None, motion_ctx: MotionContext::default(), on_select: None,
        }
    }
    pub fn justified(mut self, justified: bool) -> Self { self.justified = justified; self }
    pub fn actions(mut self, el: impl IntoElement) -> Self { self.actions = Some(el.into_any_element()); self }
    pub fn panel(mut self, el: impl IntoElement) -> Self { self.panel = Some(el.into_any_element()); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext { reduce_motion_override: r }; self
    }
    pub fn on_select(mut self, f: impl Fn(usize, &SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f)); self
    }

    pub(super) fn id(&self) -> &ElementId { &self.id }

    pub(super) fn into_id_actions_panel(self) -> (ElementId, Option<AnyElement>, Option<AnyElement>) {
        (self.id, self.actions, self.panel)
    }

    pub(super) fn render_strip(&self, scroll: Option<&ScrollHandle>, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let active_ix = self.active_index.min(self.tabs.len().saturating_sub(1));
        let tab_handles: Vec<FocusHandle> = (0..self.tabs.len())
            .map(|ix| keyed_focus_handle(&self.id, format!("tab-fh-{ix}"), None, window, cx))
            .collect();
        let list_fh = keyed_focus_handle(&self.id, "tablist-fh", None, window, cx);

        let tabs_for_keys = self.tabs.clone();
        let on_sel_keys = self.on_select.clone();
        let handles_keys = tab_handles.clone();
        let mut bar = div()
            .id(child_id(&self.id, "tablist"))
            .role(Role::TabList)
            .track_focus(&list_fh)
            .flex().items_center().gap(px(SpacingScale::S1))
            .when(self.justified, |d| d.w_full())
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if let Some(nx) = next_tab_index(&tabs_for_keys, active_ix, &ev.keystroke.key.to_ascii_lowercase()) {
                    if let Some(fh) = handles_keys.get(nx) { fh.focus(w, cx); }
                    if let Some(cb) = &on_sel_keys { cb(nx, &tabs_for_keys[nx].id, w, cx); }
                    cx.stop_propagation();
                }
            });
        if let Some(handle) = scroll { bar = bar.overflow_x_scroll().track_scroll(handle); }

        for (ix, tab) in self.tabs.iter().enumerate() {
            let selected = ix == active_ix;
            let tid = child_id(&self.id, format!("tab-{ix}"));
            let target = if selected { 1.0_f32 } else { 0.0_f32 };
            let ind_p = if self.motion_ctx.is_reduced(cx) {
                target
            } else {
                let pol = Transition::new(DurationToken::Medium.duration())
                    .easing(PajamasEasing::OutCubic.to_gpui_easing())
                    .reduced_motion(ReducedMotion::Finish);
                transition(child_id(&tid, "ind"), target, pol, window, cx)
            };

            let fg = if tab.disabled { t.text_disabled } else if selected { t.text_strong } else { t.text_subtle };
            let mut btn = div()
                .id(tid.clone()).role(Role::Tab).aria_selected(selected).relative()
                .flex().items_center().gap(px(SpacingScale::S2_5))
                .when(self.justified, |d| d.flex_1().justify_center())
                .when(!self.justified, |d| d.flex_shrink_0())
                .px(px(SpacingScale::S4)).py(px(SpacingScale::S5))
                .rounded_t(BorderRadius::Md.px())
                .border_b_2().border_color(transparent_black())
                .text_size(TypeScale::S300.px())
                .text_color(fg.hsla())
                .when(selected, |d| d.font_weight(FontWeightToken::Bold.weight()));

            if let Some(icon) = &tab.icon {
                btn = btn.child(GlIcon::new(icon.clone()).size(GlIconSize::Px16).color(fg.hsla()).build(cx));
            }
            btn = btn.child(tab.label.clone());
            if let Some(badge) = &tab.badge {
                btn = btn.child(GlBadge::new(child_id(&tid, "b")).label(badge.clone()).variant(GlBadgeVariant::Neutral).render(cx));
            }
            if ind_p > 0.01 {
                btn = btn.child(
                    div().absolute().left_0().right_0().bottom(px(-2.0)).h(px(2.0)).bg(t.tab_indicator.hsla()).opacity(ind_p),
                );
            }
            if !tab.disabled {
                let on_sel = self.on_select.clone();
                let on_sel_key = self.on_select.clone();
                let tab_id = tab.id.clone();
                let tab_id_key = tab.id.clone();
                let fh = tab_handles[ix].clone();
                let hover_border = if selected { t.tab_indicator.hsla() } else { t.border_strong.hsla() };
                btn = btn
                    .track_focus(&fh)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(t.text_strong.hsla()).border_color(hover_border))
                    .active(move |s| s.text_color(t.text_strong.hsla()))
                    .focus(move |s| s.shadow(FocusRing::shadows(dark)))
                    .on_click(move |_, w, cx| if let Some(cb) = &on_sel { cb(ix, &tab_id, w, cx); })
                    .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                        if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                            if let Some(cb) = &on_sel_key { cb(ix, &tab_id_key, w, cx); }
                            cx.stop_propagation();
                        }
                    });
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
            .children(self.actions.map(|a| div().pb(px(SpacingScale::S3)).flex_shrink_0().child(a)));
        let mut wrap = div().id(self.id).flex().flex_col().w_full().child(header);
        if let Some(panel) = self.panel { wrap = wrap.child(div().pt(px(SpacingScale::S4)).child(panel)); }
        wrap.into_any_element()
    }
}
