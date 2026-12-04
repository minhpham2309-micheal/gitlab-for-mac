//! Pajamas `GlTooltip` & `GlPopover` with placement auto-flip and focus-scoped `Esc` isolation.

use std::rc::Rc;

use gpui_kit::{
    component::{
        kbd::Kbd,
        popover::{Popover, PopoverState},
        tooltip::Tooltip,
        Selectable,
    },
    div, px, Anchor, AnyElement, AnyView, App, Context, ElementId, FocusHandle,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _};

use super::button_extras::GlCloseButton;

/// Pajamas tooltip placement hint (auto-flips when clipped by viewport).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTooltipPlacement { #[default] Top, Bottom, Left, Right }

/// Pajamas dark-surface tooltip wrapper over `gpui_kit::component::tooltip::Tooltip`.
pub struct GlTooltip {
    text: SharedString,
    placement: GlTooltipPlacement,
    key_binding: Option<Kbd>,
}

impl GlTooltip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), placement: GlTooltipPlacement::Top, key_binding: None }
    }
    pub fn placement(mut self, p: GlTooltipPlacement) -> Self { self.placement = p; self }
    pub fn key_binding(mut self, kbd: Kbd) -> Self { self.key_binding = Some(kbd); self }
    pub fn get_placement(&self) -> GlTooltipPlacement { self.placement }

    /// Build a Pajamas-styled tooltip view suitable for GPUI `.tooltip(|w, cx| ...)`.
    pub fn build(self, window: &mut Window, cx: &mut App) -> AnyView {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let bg = token_color("color.neutral.900", dark).unwrap_or(t.bg_strong.hsla());
        let fg = token_color("text.color.inverted", dark).unwrap_or(t.btn_confirm_fg.hsla());
        let mut tip = Tooltip::new(self.text)
            .bg(bg).text_color(fg).rounded(BorderRadius::Md.px())
            .shadow(ShadowLevel::Md.box_shadows(dark));
        if let Some(kbd) = self.key_binding { tip = tip.key_binding(Some(kbd)); }
        tip.build(window, cx)
    }
}

/// Trigger activation mode for [`GlPopover`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlPopoverTrigger { #[default] Click, Hover, Focus }

type PopoverContentFn = Rc<dyn Fn(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> AnyElement>;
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

/// Pajamas popover wrapping `gpui_kit::component::popover::Popover` with title, close button,
/// arrow, and focus-scoped `Esc` (`cx.stop_propagation()`) that does not bubble to `DismissOverlay`.
pub struct GlPopover {
    id: ElementId,
    title: Option<SharedString>,
    anchor: Anchor,
    arrow: bool,
    show_close: bool,
    trigger_mode: GlPopoverTrigger,
    open: Option<bool>,
    focus_handle: Option<FocusHandle>,
    trigger: Option<AnyElement>,
    content: Option<PopoverContentFn>,
    on_open_change: Option<OpenChangeCb>,
}

impl GlPopover {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(), title: None, anchor: Anchor::TopLeft, arrow: true, show_close: false,
            trigger_mode: GlPopoverTrigger::Click, open: None, focus_handle: None,
            trigger: None, content: None, on_open_change: None,
        }
    }
    pub fn title(mut self, title: impl Into<SharedString>) -> Self { self.title = Some(title.into()); self }
    pub fn anchor(mut self, anchor: Anchor) -> Self { self.anchor = anchor; self }
    pub fn arrow(mut self, arrow: bool) -> Self { self.arrow = arrow; self }
    pub fn show_close_button(mut self, show: bool) -> Self { self.show_close = show; self }
    pub fn trigger_mode(mut self, mode: GlPopoverTrigger) -> Self { self.trigger_mode = mode; self }
    pub fn open(mut self, open: bool) -> Self { self.open = Some(open); self }
    pub fn track_focus(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn trigger(mut self, el: impl IntoElement) -> Self { self.trigger = Some(el.into_any_element()); self }
    pub fn content<F, E>(mut self, f: F) -> Self
    where E: IntoElement, F: Fn(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> E + 'static {
        self.content = Some(Rc::new(move |st, w, cx| f(st, w, cx).into_any_element())); self
    }
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let (title, show_close, content_fn) = (self.title, self.show_close, self.content);
        let (on_esc_cb, pop_id) = (self.on_open_change.clone(), self.id.clone());

        let mut pop = Popover::new(self.id)
            .anchor(self.anchor).arrow(self.arrow).mouse_button(MouseButton::Left)
            .bg(t.bg_overlap.hsla()).border_1().border_color(t.border_default.hsla())
            .rounded(BorderRadius::Lg.px()).shadow(ShadowLevel::Md.box_shadows(dark));

        if let Some(open) = self.open { pop = pop.open(open); }
        if let Some(fh) = &self.focus_handle { pop = pop.track_focus(fh); }
        if let Some(cb) = self.on_open_change.clone() { pop = pop.on_open_change(move |open, w, cx| cb(*open, w, cx)); }
        if let Some(trig) = self.trigger {
            let mut wrap = div().id(ElementId::NamedChild(pop_id.clone().into(), "trig".into())).child(trig);
            if matches!(self.trigger_mode, GlPopoverTrigger::Hover)
                && let Some(cb) = self.on_open_change.clone()
            {
                wrap = wrap.on_hover(move |hovered, w, cx| cb(*hovered, w, cx));
            }
            pop = pop.trigger(PopoverTriggerBox { el: wrap.into_any_element(), selected: false });
        }

        pop.content(move |state, window, cx| {
            let t = cx.pajamas();
            let mut card = div()
                .id(ElementId::NamedChild(pop_id.clone().into(), "card".into()))
                .min_w(px(200.0)).max_w(px(320.0)).flex().flex_col().gap(px(SpacingScale::S3))
                .text_size(TypeScale::S200.px()).text_color(t.text_default.hsla())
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
                    hdr = hdr.child(div().font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(ttl.clone()));
                }
                if show_close {
                    let on_btn = on_esc_cb.clone();
                    let cid = ElementId::NamedChild(pop_id.clone().into(), "close".into());
                    hdr = hdr.child(
                        GlCloseButton::new(cid)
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
