//! Pajamas `GlDrawer` rendered in a root `deferred` overlay driven by `Presence` (`200ms OutCubic`).
//!
//! Renders as a non-modal `<aside>` (`Role::Complementary`) by default with `16px` left
//! corners, scrollable body + non-blocking `32px` gradient scrim, `bg-overlap` footer, and
//! [`GlDrawerController`] for `DismissOverlay` / `HostChanged` / `TabActiveChanged` cleanup.

use std::rc::Rc;

use gpui_kit::{
    base::FocusTrapElement as _, deferred, div, hsla, linear_color_stop, linear_gradient, px,
    AnyElement, App, Context, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    apply_heading, BorderRadius, FocusRing, HeadingLevel, ShadowLevel, SpacingScale,
};
use crate::gpui_app::pajamas::motion::{
    presets::{drawer_slide_offset_px, drawer_slide_presence},
    MotionContext,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::{button_extras::GlCloseButton, child_id, keyed_focus_handle};

type CloseCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Pajamas drawer width variants (`default` 400px, `sidebar` 290px).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlDrawerVariant { #[default] Default, Sidebar }

impl GlDrawerVariant {
    pub const fn width_px(self) -> f32 {
        match self { Self::Default => 400.0, Self::Sidebar => 290.0 }
    }
}

/// Overlay lifecycle handle integrated with `AppShell::dismiss_top_overlay` & navigation resets.
#[derive(Debug, Default)]
pub struct GlDrawerController { open: bool }

impl GlDrawerController {
    pub fn is_open(&self) -> bool { self.open }
    pub fn open(&mut self, cx: &mut Context<Self>) { if !self.open { self.open = true; cx.notify(); } }
    pub fn dismiss(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.open { return false; }
        self.open = false;
        cx.notify();
        true
    }
}

/// Pajamas right-anchored slide-over drawer (`<aside>` by default; optional modal backdrop).
pub struct GlDrawer {
    id: ElementId,
    open: bool,
    variant: GlDrawerVariant,
    title: SharedString,
    dismissible: bool,
    modal: bool,
    focus_handle: Option<FocusHandle>,
    controller: Option<Entity<GlDrawerController>>,
    body: Option<AnyElement>,
    footer: Option<AnyElement>,
    motion_ctx: MotionContext,
    on_close: Option<CloseCb>,
}

impl GlDrawer {
    pub fn new(id: impl Into<ElementId>, open: bool, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), open, variant: GlDrawerVariant::Default, title: title.into(),
            dismissible: true, modal: false, focus_handle: None, controller: None, body: None,
            footer: None, motion_ctx: MotionContext::default(), on_close: None,
        }
    }
    pub fn variant(mut self, v: GlDrawerVariant) -> Self { self.variant = v; self }
    pub fn dismissible(mut self, d: bool) -> Self { self.dismissible = d; self }
    pub fn modal(mut self, m: bool) -> Self { self.modal = m; self }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn controller(mut self, c: Entity<GlDrawerController>) -> Self { self.controller = Some(c); self }
    pub fn body(mut self, el: impl IntoElement) -> Self { self.body = Some(el.into_any_element()); self }
    pub fn footer(mut self, el: impl IntoElement) -> Self { self.footer = Some(el.into_any_element()); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext { reduce_motion_override: r }; self
    }
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f)); self
    }

    pub fn render(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let is_open = self.controller.as_ref().map(|c| c.read(cx).is_open()).unwrap_or(self.open);
        let sample = drawer_slide_presence(self.id.clone(), is_open, self.motion_ctx, window, cx);
        if !sample.should_render() { return div().into_any_element(); }

        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let (overlap_bg, border) = (t.bg_overlap.hsla(), t.border_default.hsla());
        let width_px = self.variant.width_px();
        let offset_x = drawer_slide_offset_px(width_px, sample.progress);
        let focus_handle = keyed_focus_handle(&self.id, "focus", self.focus_handle.take(), window, cx);

        let (dismiss_cb, dismiss_ctrl) = (self.on_close.clone(), self.controller.clone());
        let trigger_close: CloseCb = Rc::new(move |w, cx| {
            if let Some(ctrl) = &dismiss_ctrl { let _ = ctrl.update(cx, |c, cx| c.dismiss(cx)); }
            if let Some(cb) = &dismiss_cb { cb(w, cx); }
        });

        let mut header = div()
            .flex().items_center().justify_between().gap(px(SpacingScale::S3))
            .p(px(SpacingScale::S5)).bg(overlap_bg).border_b_1().border_color(border)
            .child(apply_heading(div().text_color(t.text_heading.hsla()).child(self.title), HeadingLevel::H3));
        if self.dismissible {
            let cb = trigger_close.clone();
            header = header.child(GlCloseButton::new(child_id(&self.id, "close")).on_click(move |_, w, cx| cb(w, cx)).render(cx));
        }

        let body_scroll = div()
            .id(child_id(&self.id, "body-scroll"))
            .flex_1().min_h_0().overflow_y_scroll().p(px(SpacingScale::S5))
            .children(self.body);
        let scrim = div()
            .absolute().left_0().right_0().bottom_0().h(px(32.0))
            .bg(linear_gradient(
                180.0,
                linear_color_stop(overlap_bg.opacity(0.0), 0.0),
                linear_color_stop(overlap_bg, 1.0),
            ));
        let body_wrap = div().relative().flex_1().min_h_0().flex().flex_col().child(body_scroll).child(scrim);

        let dismissible = self.dismissible;
        let close_esc = trigger_close.clone();
        let role = if self.modal { Role::Dialog } else { Role::Complementary };
        let mut panel = div()
            .id(child_id(&self.id, "panel"))
            .role(role).track_focus(&focus_handle)
            .focus(move |s| s.shadow(FocusRing::shadows(dark)))
            .w(px(width_px)).h_full().mr(px(-offset_x)).flex().flex_col().overflow_hidden()
            .bg(overlap_bg).rounded_l(BorderRadius::Xl2.px())
            .border_l_1().border_color(border)
            .shadow(ShadowLevel::Lg.box_shadows(dark)).occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                    if dismissible { close_esc(w, cx); }
                    cx.stop_propagation();
                }
            })
            .child(header).child(body_wrap);

        if let Some(footer) = self.footer {
            panel = panel.child(div().p(px(SpacingScale::S5)).bg(overlap_bg).border_t_1().border_color(border).child(footer));
        }

        let overlay = if self.modal {
            let trap_id = child_id(&self.id, "trap");
            let scrim_alpha = 0.32 * sample.progress;
            div()
                .id(self.id).absolute().inset_0().flex().justify_end()
                .bg(hsla(0.0, 0.0, 0.0, scrim_alpha))
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    if dismissible { trigger_close(w, cx); }
                    cx.stop_propagation();
                })
                .child(panel.focus_trap(trap_id, &focus_handle))
        } else {
            div().id(self.id).absolute().top_0().right_0().bottom_0().flex().justify_end().child(panel)
        };
        deferred(overlay).with_priority(30).into_any_element()
    }
}
