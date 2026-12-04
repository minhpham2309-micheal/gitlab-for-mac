//! Pajamas `GlDrawer` rendered in a root `deferred` overlay driven by `Presence` (`200ms OutCubic`).
//!
//! Animates right-edge slide-in & slide-out without immediate unmount, traps focus via
//! `FocusTrapElement`, renders sticky header/footer with gradient scrim, and exposes
//! [`GlDrawerController`] for `DismissOverlay` / `HostChanged` / `TabActiveChanged` cleanup.

use std::rc::Rc;

use gpui_kit::{
    base::FocusTrapElement as _, deferred, div, hsla, px, AnyElement, App, Context, ElementId,
    Entity, FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    FontWeightToken, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::motion::{
    presets::{drawer_slide_offset_px, drawer_slide_presence},
    MotionContext,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::button_extras::GlCloseButton;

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

/// Pajamas right-anchored slide-over drawer with `Presence` enter/exit motion and focus trap.
pub struct GlDrawer {
    id: ElementId,
    open: bool,
    variant: GlDrawerVariant,
    title: SharedString,
    dismissible: bool,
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
            dismissible: true, focus_handle: None, controller: None, body: None, footer: None,
            motion_ctx: MotionContext::default(), on_close: None,
        }
    }
    pub fn variant(mut self, v: GlDrawerVariant) -> Self { self.variant = v; self }
    pub fn dismissible(mut self, d: bool) -> Self { self.dismissible = d; self }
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

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let is_open = self.controller.as_ref().map(|c| c.read(cx).is_open()).unwrap_or(self.open);
        let sample = drawer_slide_presence(self.id.clone(), is_open, self.motion_ctx, window, cx);
        if !sample.should_render() { return div().into_any_element(); }

        let t = cx.pajamas();
        let width_px = self.variant.width_px();
        let offset_x = drawer_slide_offset_px(width_px, sample.progress);
        let scrim_alpha = 0.32 * sample.progress;
        let fh_id = ElementId::NamedChild(self.id.clone().into(), "focus".into());
        let focus_handle = self.focus_handle.unwrap_or_else(|| {
            window.use_keyed_state(fh_id, cx, |_, cx| cx.focus_handle()).read(cx).clone()
        });

        let (dismiss_cb, dismiss_ctrl) = (self.on_close.clone(), self.controller.clone());
        let trigger_close: CloseCb = Rc::new(move |w, cx| {
            if let Some(ctrl) = &dismiss_ctrl { let _ = ctrl.update(cx, |c, cx| c.dismiss(cx)); }
            if let Some(cb) = &dismiss_cb { cb(w, cx); }
        });

        let mut header = div()
            .flex().items_center().justify_between().gap(px(SpacingScale::S3))
            .px(px(SpacingScale::S5)).py(px(SpacingScale::S4))
            .border_b_1().border_color(t.border_default.hsla())
            .child(
                div().text_size(TypeScale::S500.px()).font_weight(FontWeightToken::Bold.weight())
                    .text_color(t.text_heading.hsla()).child(self.title),
            );
        if self.dismissible {
            let cb = trigger_close.clone();
            let cid = ElementId::NamedChild(self.id.clone().into(), "close".into());
            header = header.child(GlCloseButton::new(cid).on_click(move |_, w, cx| cb(w, cx)).render(cx));
        }

        let mut body_wrap = div().relative().flex_1().min_h_0().overflow_hidden().p(px(SpacingScale::S5));
        if let Some(body) = self.body { body_wrap = body_wrap.child(body); }
        body_wrap = body_wrap.child(
            div().absolute().left_0().right_0().bottom_0().h(px(16.0)).bg(t.bg_overlap.hsla().opacity(0.65)),
        );

        let dismissible = self.dismissible;
        let close_esc = trigger_close.clone();
        let mut panel = div()
            .id(ElementId::NamedChild(self.id.clone().into(), "panel".into()))
            .role(Role::Dialog).track_focus(&focus_handle)
            .w(px(width_px)).h_full().mr(px(-offset_x)).flex().flex_col()
            .bg(t.bg_overlap.hsla()).border_l_1().border_color(t.border_default.hsla())
            .shadow(ShadowLevel::Lg.box_shadows(cx.pajamas_is_dark())).occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                    if dismissible { close_esc(w, cx); }
                    cx.stop_propagation();
                }
            })
            .child(header).child(body_wrap);

        if let Some(footer) = self.footer {
            panel = panel.child(
                div().px(px(SpacingScale::S5)).py(px(SpacingScale::S4))
                    .border_t_1().border_color(t.border_default.hsla()).bg(t.bg_subtle.hsla()).child(footer),
            );
        }

        let trap_id = ElementId::NamedChild(self.id.clone().into(), "trap".into());
        let trapped = panel.focus_trap(trap_id, &focus_handle);
        let backdrop = div()
            .id(self.id).absolute().inset_0().flex().justify_end()
            .bg(hsla(0.0, 0.0, 0.0, scrim_alpha))
            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                if dismissible { trigger_close(w, cx); }
                cx.stop_propagation();
            })
            .child(trapped);

        deferred(backdrop).with_priority(30).into_any_element()
    }
}
