//! Pajamas `GlPopover` (`bg-overlap`, borderless, `max-w:280px`, `12px` body, focus/hover/click triggers).

use std::rc::Rc;

use gpui_kit::{
    component::{
        popover::{Popover, PopoverState},
        Selectable,
    },
    div, px, Anchor, AnyElement, App, Context, ElementId, FocusHandle, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, FontWeightToken, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::{button_extras::GlCloseButton, child_id, keyed_focus_handle};

/// Trigger activation mode for [`GlPopover`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlPopoverTrigger { #[default] Click, Hover, Focus }

type PopoverContentFn =
    Rc<dyn Fn(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> AnyElement>;
type OpenChangeCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
struct PopoverTriggerBox { el: AnyElement, selected: bool }

impl Selectable for PopoverTriggerBox {
    fn selected(mut self, selected: bool) -> Self { self.selected = selected; self }
    fn is_selected(&self) -> bool { self.selected }
}

impl RenderOnce for PopoverTriggerBox {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement { self.el }
}

/// Pajamas popover wrapping `gpui_kit::component::popover::Popover` with borderless `bg-overlap`,
/// `max-w: 280px`, `12px` body, `Trigger::{Click, Hover, Focus}`, and focus-scoped `Esc`.
pub struct GlPopover {
    id: ElementId,
    title: Option<SharedString>,
    anchor: Anchor,
    arrow: bool,
    show_close: bool,
    trigger_mode: GlPopoverTrigger,
    open: Option<bool>,
    focus_handle: Option<FocusHandle>,
    trigger_focus_handle: Option<FocusHandle>,
    trigger: Option<AnyElement>,
    content: Option<PopoverContentFn>,
    on_open_change: Option<OpenChangeCb>,
}

impl GlPopover {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(), title: None, anchor: Anchor::TopLeft, arrow: true, show_close: false,
            trigger_mode: GlPopoverTrigger::Click, open: None, focus_handle: None,
            trigger_focus_handle: None, trigger: None, content: None, on_open_change: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self { self.title = Some(title.into()); self }
    pub fn anchor(mut self, anchor: Anchor) -> Self { self.anchor = anchor; self }
    pub fn arrow(mut self, arrow: bool) -> Self { self.arrow = arrow; self }
    pub fn show_close_button(mut self, show: bool) -> Self { self.show_close = show; self }
    pub fn trigger_mode(mut self, mode: GlPopoverTrigger) -> Self { self.trigger_mode = mode; self }
    pub fn open(mut self, open: bool) -> Self { self.open = Some(open); self }
    pub fn track_focus(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn trigger_focus_handle(mut self, fh: FocusHandle) -> Self { self.trigger_focus_handle = Some(fh); self }
    pub fn trigger(mut self, el: impl IntoElement) -> Self { self.trigger = Some(el.into_any_element()); self }
    pub fn content<F, E>(mut self, f: F) -> Self
    where
        E: IntoElement,
        F: Fn(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> E + 'static,
    {
        self.content = Some(Rc::new(move |st, w, cx| f(st, w, cx).into_any_element()));
        self
    }
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }

    /// Render with window-keyed trigger/content focus wiring (`GlPopoverTrigger::Focus` opens on focus-enter
    /// and stays dismissible via Escape or Close button without snapping shut when interacting inside content).
    pub fn render_focusable(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let trig_fh = keyed_focus_handle(&self.id, "focus-trig", self.trigger_focus_handle.take(), window, cx);
        let content_fh = keyed_focus_handle(&self.id, "focus-content", self.focus_handle.take(), window, cx);
        if self.open.is_none() && matches!(self.trigger_mode, GlPopoverTrigger::Focus) {
            let st = window.use_keyed_state(child_id(&self.id, "focus-st"), cx, |_, _| (false, false));
            let trig_focused = trig_fh.is_focused(window);
            let content_focused = content_fh.contains_focused(window, cx);
            let (mut open, was_trig_focused) = *st.read(cx);
            if trig_focused && !was_trig_focused {
                open = true;
            } else if !trig_focused && !content_focused && was_trig_focused {
                open = false;
            }
            if (open, trig_focused) != *st.read(cx) {
                st.update(cx, |s, _| *s = (open, trig_focused));
            }
            let ext_cb = self.on_open_change.take();
            let st_cb = st.clone();
            self.on_open_change = Some(Rc::new(move |next, w, cx| {
                st_cb.update(cx, |s, cx| { s.0 = next; cx.notify(); });
                if let Some(cb) = &ext_cb { cb(next, w, cx); }
            }));
            self.open = Some(open);
        }
        self.trigger_focus_handle = Some(trig_fh);
        self.focus_handle = Some(content_fh);
        self.render(cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let (title, show_close, content_fn) = (self.title, self.show_close, self.content);
        let (on_esc_cb, pop_id) = (self.on_open_change.clone(), self.id.clone());

        let mut pop = Popover::new(self.id)
            .anchor(self.anchor).arrow(self.arrow).mouse_button(MouseButton::Left)
            .bg(t.bg_overlap.hsla()).border_0().rounded(BorderRadius::Lg.px())
            .shadow(ShadowLevel::Md.box_shadows(dark));

        if let Some(open) = self.open { pop = pop.open(open); }
        if let Some(fh) = &self.focus_handle { pop = pop.track_focus(fh); }
        if let Some(cb) = self.on_open_change.clone() {
            pop = pop.on_open_change(move |open, w, cx| cb(*open, w, cx));
        }
        if let Some(trig) = self.trigger {
            let mut wrap = div().id(child_id(&pop_id, "trig")).child(trig);
            if matches!(self.trigger_mode, GlPopoverTrigger::Hover)
                && let Some(cb) = self.on_open_change.clone()
            {
                wrap = wrap.on_hover(move |hovered, w, cx| cb(*hovered, w, cx));
            }
            if let Some(tfh) = &self.trigger_focus_handle {
                let cb = self.on_open_change.clone();
                let focus_mode = matches!(self.trigger_mode, GlPopoverTrigger::Focus);
                wrap = wrap
                    .track_focus(tfh)
                    .focus(move |s| s.shadow(FocusRing::shadows(dark)))
                    .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                        let key = ev.keystroke.key.as_str();
                        let next_open = if focus_mode && matches!(key, "enter" | "space") {
                            Some(true)
                        } else if key.eq_ignore_ascii_case("escape") {
                            Some(false)
                        } else {
                            None
                        };
                        if let Some(open) = next_open {
                            if let Some(cb) = &cb { cb(open, w, cx); }
                            cx.stop_propagation();
                        }
                    });
            }
            pop = pop.trigger(PopoverTriggerBox { el: wrap.into_any_element(), selected: false });
        }

        pop.content(move |state, window, cx| {
            let t = cx.pajamas();
            let mut card = div()
                .id(child_id(&pop_id, "card"))
                .min_w(px(180.0)).max_w(px(280.0))
                .flex().flex_col().gap(px(SpacingScale::S3))
                .text_size(TypeScale::S100.px()).text_color(t.text_default.hsla())
                .on_key_down({
                    let on_esc = on_esc_cb.clone();
                    cx.listener(move |st, ev: &KeyDownEvent, w, cx| {
                        if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                            st.dismiss(w, cx);
                            if let Some(cb) = &on_esc { cb(false, w, cx); }
                            cx.stop_propagation();
                        }
                    })
                });
            if title.is_some() || show_close {
                let mut hdr = div()
                    .flex().items_center().justify_between().gap(px(SpacingScale::S2))
                    .pb(px(SpacingScale::S2)).border_b_1().border_color(t.border_subtle.hsla());
                if let Some(ttl) = &title {
                    hdr = hdr.child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight()).text_color(t.text_heading.hsla()).child(ttl.clone()));
                }
                if show_close {
                    let on_btn = on_esc_cb.clone();
                    hdr = hdr.child(
                        GlCloseButton::new(child_id(&pop_id, "close"))
                            .on_click(cx.listener(move |st, _, w, cx| {
                                st.dismiss(w, cx);
                                if let Some(cb) = &on_btn { cb(false, w, cx); }
                            }))
                            .render(cx),
                    );
                }
                card = card.child(hdr);
            }
            if let Some(cfn) = &content_fn { card = card.child(cfn(state, window, cx)); }
            card.into_any_element()
        })
        .into_any_element()
    }
}
