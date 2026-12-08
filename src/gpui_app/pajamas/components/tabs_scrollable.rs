//! Pajamas `GlScrollableTabs` wrapping [`GlTabs`] with scroll controls and edge fade overlays.

use gpui_kit::{
    div, linear_color_stop, linear_gradient, px, AnyElement, App, ElementId,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, GlIcon, GlIconSize, SpacingScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::tabs::{GlTab, GlTabs};
use super::{child_id, keyed_focus_handle};

/// Horizontal scrollable Pajamas tabs with left/right scroll buttons and non-blocking edge fades.
pub struct GlScrollableTabs {
    tabs: GlTabs,
}

impl GlScrollableTabs {
    pub fn new(id: impl Into<ElementId>, tabs: Vec<GlTab>, active_index: usize) -> Self {
        Self { tabs: GlTabs::new(id, tabs, active_index) }
    }

    pub fn justified(mut self, justified: bool) -> Self {
        self.tabs = self.tabs.justified(justified);
        self
    }

    pub fn actions(mut self, el: impl IntoElement) -> Self {
        self.tabs = self.tabs.actions(el);
        self
    }

    pub fn panel(mut self, el: impl IntoElement) -> Self {
        self.tabs = self.tabs.panel(el);
        self
    }

    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.tabs = self.tabs.reduce_motion_override(r);
        self
    }

    pub fn on_select(
        mut self,
        f: impl Fn(usize, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.tabs = self.tabs.on_select(f);
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let handle = window.use_keyed_state(child_id(self.tabs.id(), "scroll-handle"), cx, |_, _| ScrollHandle::new()).read(cx).clone();
        let strip = self.tabs.render_strip(Some(&handle), window, cx);

        let nav = |suffix: &'static str, icon: &'static str, label: &'static str, delta: f32, h: ScrollHandle, window: &mut Window, cx: &mut App| {
            let bid = child_id(self.tabs.id(), suffix);
            let fh = keyed_focus_handle(&bid, "fh", None, window, cx);
            let h_key = h.clone();
            div()
                .id(bid)
                .role(Role::Button)
                .track_focus(&fh)
                .aria_label(label)
                .p(px(SpacingScale::S2))
                .rounded(BorderRadius::Lg.px())
                .cursor_pointer()
                .hover(move |s| s.bg(t.bg_subtle.hsla()))
                .focus(move |s| s.shadow(FocusRing::shadows(dark)))
                .child(GlIcon::new(icon).size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx))
                .on_click(move |_, _, _| {
                    let mut o = h.offset();
                    o.x = (o.x + px(delta)).min(px(0.0));
                    h.set_offset(o);
                })
                .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                        let mut o = h_key.offset();
                        o.x = (o.x + px(delta)).min(px(0.0));
                        h_key.set_offset(o);
                        cx.stop_propagation();
                    }
                })
        };

        let left_btn = nav("scroll-left", "chevron-left", "Scroll tabs left", 120.0, handle.clone(), window, cx);
        let right_btn = nav("scroll-right", "chevron-right", "Scroll tabs right", -120.0, handle, window, cx);
        let bg = t.bg_default.hsla();
        let fade = |angle| linear_gradient(angle, linear_color_stop(bg, 0.0), linear_color_stop(bg.opacity(0.0), 1.0));
        let strip_wrap = div()
            .relative()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .child(strip)
            .child(div().absolute().left_0().top_0().bottom_0().w(px(16.0)).bg(fade(90.0)))
            .child(div().absolute().right_0().top_0().bottom_0().w(px(16.0)).bg(fade(270.0)));

        let (id, actions, panel) = self.tabs.into_id_actions_panel();
        let header = div()
            .flex()
            .items_center()
            .w_full()
            .gap(px(SpacingScale::S1))
            .border_b_1()
            .border_color(t.border_default.hsla())
            .child(left_btn)
            .child(strip_wrap)
            .child(right_btn)
            .children(actions.map(|a| div().pl(px(SpacingScale::S2)).flex_shrink_0().child(a)));

        let mut wrap = div().id(id).flex().flex_col().w_full().child(header);
        if let Some(panel) = panel {
            wrap = wrap.child(div().pt(px(SpacingScale::S4)).child(panel));
        }
        wrap.into_any_element()
    }
}
