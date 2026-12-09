//! Pajamas `GlBaseDropdown`: borderless `ShadowLevel::Md` surface, `248px`/`248–456px` widths,
//! `8px` offset + pointer arrow, `100/200ms` transitions, keyboard open, and `FocusReturnHandle`.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    base::{
        motion::{Presence, Transition},
        Align, Positioner, ResolvedPosition,
    },
    deferred, div, px, AnyElement, App, Bounds, ElementId, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::a11y::FocusReturnHandle;
use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedChevronDownUpIcon};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _};

pub use super::dropdown_colors::{GlDropdownColors, GlDropdownWidth};

type OpenChangeCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type PanelKeyCb = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;
type PanelBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

fn restore_and_close(
    ret: &Entity<FocusReturnHandle>,
    cb: &Option<OpenChangeCb>,
    window: &mut Window,
    cx: &mut App,
) {
    ret.read(cx).clone().restore(window, cx);
    if let Some(cb) = cb {
        cb(false, window, cx);
    }
}

/// Shared floating dropdown foundation with `Positioner` auto-flip, `Presence` (`200ms` in / `100ms` out),
/// `16px` `GlAnimatedChevronDownUpIcon`, keyboard open, outside-click dismiss, and `FocusReturnHandle`.
pub struct GlBaseDropdown {
    id: ElementId,
    open: bool,
    trigger_label: SharedString,
    custom_trigger: Option<AnyElement>,
    align: Align,
    width: GlDropdownWidth,
    panel_match_trigger_width: bool,
    show_arrow: bool,
    disabled: bool,
    focus_handle: Option<FocusHandle>,
    motion_ctx: MotionContext,
    on_open_change: Option<OpenChangeCb>,
    on_panel_key_down: Option<PanelKeyCb>,
    panel: Option<PanelBuilder>,
}

impl GlBaseDropdown {
    pub fn new(id: impl Into<ElementId>, open: bool, trigger_label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), open, trigger_label: trigger_label.into(), custom_trigger: None,
            align: Align::Start, width: GlDropdownWidth::Md, panel_match_trigger_width: false,
            show_arrow: true, disabled: false, focus_handle: None,
            motion_ctx: MotionContext::default(), on_open_change: None, on_panel_key_down: None, panel: None,
        }
    }
    pub fn trigger_element(mut self, el: impl IntoElement) -> Self { self.custom_trigger = Some(el.into_any_element()); self }
    pub fn align(mut self, align: Align) -> Self { self.align = align; self }
    pub fn width(mut self, width: GlDropdownWidth) -> Self { self.width = width; self }
    pub fn panel_match_trigger_width(mut self, match_w: bool) -> Self { self.panel_match_trigger_width = match_w; self }
    pub fn show_arrow(mut self, show: bool) -> Self { self.show_arrow = show; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn track_focus(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self { self.motion_ctx = MotionContext::with_override(r); self }
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self { self.on_open_change = Some(Rc::new(f)); self }
    /// Attach key handler directly to the focus-tracking panel surface (receives both panel-focused and bubbled keys).
    pub fn on_panel_key_down(mut self, f: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_panel_key_down = Some(Rc::new(f)); self
    }
    pub fn panel(mut self, f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self { self.panel = Some(Rc::new(f)); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let colors = GlDropdownColors::resolve(dark);
        let child_id = |name: &'static str| ElementId::NamedChild(self.id.clone().into(), name.into());
        let bounds_st = window.use_keyed_state(child_id("bounds"), cx, |_, _| Rc::new(Cell::new(Bounds::<Pixels>::default())));
        let bounds_cell = bounds_st.read(cx).clone();
        let trigger_bounds = bounds_cell.get();

        let trig_fh = self.focus_handle.unwrap_or_else(|| {
            window.use_keyed_state(child_id("trig-fh"), cx, |_, cx| cx.focus_handle()).read(cx).clone()
        });
        let panel_fh = window.use_keyed_state(child_id("panel-fh"), cx, |_, cx| cx.focus_handle()).read(cx).clone();
        let ret_st = window.use_keyed_state(child_id("focus-ret"), cx, |_, _| FocusReturnHandle::default());
        let was_open_cell = window.use_keyed_state(child_id("was-open"), cx, |_, _| Rc::new(Cell::new(false))).read(cx).clone();

        let open = self.open && !self.disabled;
        let prev_open = was_open_cell.replace(open);
        if prev_open && !open && (panel_fh.contains_focused(window, cx) || window.focused(cx).is_none()) {
            let ret = ret_st.read(cx).clone();
            window.defer(cx, move |w, cx| { ret.restore(w, cx); });
        }

        let chevron = GlAnimatedChevronDownUpIcon::new(
            AnimatedIconProps::new(child_id("chev"), open)
                .size(GlIconSize::Px16)
                .color(if self.disabled { t.icon_disabled.hsla() } else { t.icon_subtle.hsla() }),
        ).render(window, cx);

        let trigger_inner: AnyElement = self.custom_trigger.unwrap_or_else(|| {
            let (bg, bd, fg) = if self.disabled {
                (
                    require_token_color(k::CONTROL_BACKGROUND_COLOR_DISABLED, dark),
                    require_token_color(k::CONTROL_BORDER_COLOR_DISABLED, dark),
                    t.text_disabled.hsla(),
                )
            } else {
                (t.bg_default.hsla(), t.control_border.hsla(), t.text_default.hsla())
            };
            let mut btn = div()
                .h(px(32.0)).flex().items_center().justify_between().gap(px(SpacingScale::S2))
                .px(px(SpacingScale::S4)).rounded(BorderRadius::Lg.px()).border_1().border_color(bd).bg(bg)
                .text_size(TypeScale::S300.px()).text_color(fg).child(self.trigger_label).child(chevron);
            if !self.disabled {
                let hover_bd = require_token_color(k::CONTROL_BORDER_COLOR_HOVER, dark);
                btn = btn.hover(move |s| s.bg(t.bg_subtle.hsla()).border_color(hover_bd));
            }
            btn.into_any_element()
        });

        let mut trigger = div()
            .id(child_id("trig"))
            .track_focus(&trig_fh)
            .focus(move |s| s.rounded(BorderRadius::Lg.px()).shadow(FocusRing::shadows(dark)))
            .child(trigger_inner)
            .test_support();

        if !self.disabled {
            let (on_toggle, on_key, p_open, p_key, t_ret, r_click, r_key) = (
                self.on_open_change.clone(), self.on_open_change.clone(),
                panel_fh.clone(), panel_fh.clone(), trig_fh.clone(), ret_st.clone(), ret_st.clone(),
            );
            trigger = trigger
                .cursor_pointer()
                .on_click(move |_, w, cx| {
                    if !open {
                        r_click.update(cx, |h, _| *h = FocusReturnHandle::from_handle(t_ret.clone()));
                        w.focus(&p_open, cx);
                        if let Some(cb) = &on_toggle { cb(true, w, cx); }
                    } else {
                        restore_and_close(&r_click, &on_toggle, w, cx);
                    }
                })
                .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                    let m = &ev.keystroke.modifiers;
                    if m.platform || m.control || m.alt { return; }
                    let key = ev.keystroke.key.as_str();
                    if !open && (key.eq_ignore_ascii_case("enter") || key.eq_ignore_ascii_case("space") || key.eq_ignore_ascii_case("down")) {
                        let ret = FocusReturnHandle::capture(w, cx);
                        r_key.update(cx, |h, _| *h = ret);
                        w.focus(&p_key, cx);
                        if let Some(cb) = &on_key { cb(true, w, cx); }
                        cx.stop_propagation();
                    } else if open && key.eq_ignore_ascii_case("escape") {
                        restore_and_close(&r_key, &on_key, w, cx);
                        cx.stop_propagation();
                    }
                });
        }

        let b_track = bounds_cell.clone();
        let mut root = div().id(self.id.clone()).relative().child(
            div().on_children_prepainted(move |bs, _, _| {
                if let Some(b) = bs.first() { b_track.set(*b); }
            }).child(trigger),
        );

        let dur = if self.motion_ctx.is_reduced(cx) { Duration::ZERO }
            else if open { DurationToken::Medium.duration() }
            else { DurationToken::Fast.duration() };
        let tr = Transition::new(dur).easing(PajamasEasing::OutCubic.to_gpui_easing());
        let sample = Presence::new(self.id.clone(), open).transition(tr).sample(window, cx);

        if sample.should_render() && let Some(panel_fn) = self.panel {
            let (on_out, on_esc, on_pkey, b_out, r_out, r_esc) = (
                self.on_open_change.clone(), self.on_open_change, self.on_panel_key_down,
                bounds_cell, ret_st.clone(), ret_st,
            );
            let (min_w, max_w) = if self.panel_match_trigger_width {
                (trigger_bounds.size.width.clamp(px(248.0), px(456.0)), px(456.0))
            } else {
                (px(self.width.min_width_px()), px(self.width.max_width_px()))
            };
            let mut surface = div()
                .id(child_id("panel")).relative().track_focus(&panel_fh).min_w(min_w).max_w(max_w)
                .rounded(BorderRadius::Lg.px()).bg(colors.bg)
                .shadow(ShadowLevel::Md.box_shadows(dark)).opacity(sample.progress).occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down_out(move |ev: &MouseDownEvent, w, cx| {
                    if open && !b_out.get().contains(&ev.position) {
                        restore_and_close(&r_out, &on_out, w, cx);
                    }
                })
                .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                    if !open { return; }
                    if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                        restore_and_close(&r_esc, &on_esc, w, cx);
                        cx.stop_propagation();
                        return;
                    }
                    if let Some(cb) = &on_pkey { cb(ev, w, cx); }
                });
            if self.show_arrow {
                let mut arrow = div().absolute().top(px(-4.0)).size(px(8.0)).bg(colors.bg).rounded(BorderRadius::Xs.px());
                arrow = if matches!(self.align, Align::End) { arrow.right(px(16.0)) } else { arrow.left(px(16.0)) };
                surface = surface.child(arrow);
            }
            let positioned = Positioner::side(trigger_bounds)
                .align(self.align).offset(px(8.0)).margin(px(8.0)).occlude()
                .on_position(|_: ResolvedPosition| {}).child(surface.child(panel_fn(window, cx)));
            root = root.child(deferred(positioned).with_priority(25));
        }
        root.into_any_element()
    }
}
