//! Pajamas `GlBaseDropdown` positioned via `gpui_kit::base::Positioner`, `Presence`, and focus-scoped `Esc`.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    base::{
        motion::{Presence, Transition},
        Align, ElementExt as _, Positioner, ResolvedPosition,
    },
    deferred, div, px, AnyElement, App, Bounds, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedChevronDownUpIcon};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::motion::{MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _, PajamasTokens};

type OpenChangeCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type PanelBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Fixed or fluid panel width presets for Pajamas dropdowns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlDropdownWidth { #[default] Fluid, Sm, Md, Lg }

impl GlDropdownWidth {
    pub const fn min_width_px(self) -> f32 {
        match self { Self::Fluid => 180.0, Self::Sm => 180.0, Self::Md => 240.0, Self::Lg => 320.0 }
    }
    pub const fn max_width_px(self) -> f32 {
        match self { Self::Fluid => 380.0, Self::Sm => 200.0, Self::Md => 280.0, Self::Lg => 400.0 }
    }
}

/// Resolved Pajamas `dropdown.*` contextual tokens.
#[derive(Debug, Clone, Copy)]
pub struct GlDropdownColors {
    pub bg: Hsla,
    pub border: Hsla,
    pub divider: Hsla,
    pub item_hover_bg: Hsla,
    pub item_text: Hsla,
    pub header_text: Hsla,
}

impl GlDropdownColors {
    pub fn resolve(dark: bool) -> Self {
        let t = PajamasTokens::for_mode(dark);
        let tk = |k: &str, fb: Hsla| token_color(k, dark).unwrap_or(fb);
        Self {
            bg: tk("dropdown.background.color", t.bg_overlap.hsla()),
            border: tk("dropdown.border.color", t.border_default.hsla()),
            divider: tk("dropdown.divider.color", t.border_subtle.hsla()),
            item_hover_bg: tk("dropdown.option.background.color.unselected.hover", t.bg_subtle.hsla()),
            item_text: tk("dropdown.option.text.color.default", t.text_default.hsla()),
            header_text: tk("dropdown.header.text.color", t.text_subtle.hsla()),
        }
    }
}

/// Shared floating dropdown foundation with `Positioner` auto-flip, `Presence` (`150ms`),
/// `GlAnimatedChevronDownUpIcon`, outside-click dismiss, and focus-scoped `Esc` isolation.
pub struct GlBaseDropdown {
    id: ElementId,
    open: bool,
    trigger_label: SharedString,
    custom_trigger: Option<AnyElement>,
    align: Align,
    width: GlDropdownWidth,
    disabled: bool,
    focus_handle: Option<FocusHandle>,
    motion_ctx: MotionContext,
    on_open_change: Option<OpenChangeCb>,
    panel: Option<PanelBuilder>,
}

impl GlBaseDropdown {
    pub fn new(id: impl Into<ElementId>, open: bool, trigger_label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), open, trigger_label: trigger_label.into(), custom_trigger: None,
            align: Align::Start, width: GlDropdownWidth::Md, disabled: false, focus_handle: None,
            motion_ctx: MotionContext::default(), on_open_change: None, panel: None,
        }
    }
    pub fn trigger_element(mut self, el: impl IntoElement) -> Self { self.custom_trigger = Some(el.into_any_element()); self }
    pub fn align(mut self, align: Align) -> Self { self.align = align; self }
    pub fn width(mut self, width: GlDropdownWidth) -> Self { self.width = width; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn track_focus(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext { reduce_motion_override: r }; self
    }
    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f)); self
    }
    pub fn panel(mut self, f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.panel = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let colors = GlDropdownColors::resolve(dark);
        let bounds_id = ElementId::NamedChild(self.id.clone().into(), "bounds".into());
        let bounds_state = window.use_keyed_state(bounds_id, cx, |_, _| Bounds::<Pixels>::default());
        let trigger_bounds = *bounds_state.read(cx);

        let fh_id = ElementId::NamedChild(self.id.clone().into(), "fh".into());
        let focus_handle = self.focus_handle.unwrap_or_else(|| {
            window.use_keyed_state(fh_id, cx, |_, cx| cx.focus_handle()).read(cx).clone()
        });

        let open = self.open && !self.disabled;
        let on_toggle = self.on_open_change.clone();
        let trig_id = ElementId::NamedChild(self.id.clone().into(), "trig".into());
        let chevron = GlAnimatedChevronDownUpIcon::new(
            AnimatedIconProps::new(ElementId::NamedChild(self.id.clone().into(), "chev".into()), open)
                .size(GlIconSize::Px12)
                .color(t.icon_subtle.hsla()),
        )
        .render(window, cx);

        let trigger_inner: AnyElement = if let Some(custom) = self.custom_trigger {
            custom
        } else {
            div()
                .h(px(32.0)).flex().items_center().justify_between().gap(px(SpacingScale::S2))
                .px(px(SpacingScale::S3)).rounded(BorderRadius::Md.px())
                .border_1().border_color(t.control_border.hsla())
                .bg(t.bg_default.hsla()).hover(move |s| s.bg(t.bg_subtle.hsla())).text_size(TypeScale::S300.px())
                .text_color(t.text_default.hsla()).child(self.trigger_label).child(chevron).into_any_element()
        };

        let bs_writer = bounds_state.clone();
        let mut trigger = div()
            .id(trig_id).track_focus(&focus_handle)
            .on_prepaint(move |b, _, cx| { bs_writer.update(cx, |slot, _| *slot = b); })
            .child(trigger_inner);

        if !self.disabled {
            let fh_focus = focus_handle.clone();
            trigger = trigger.cursor_pointer().on_click(move |_, w, cx| {
                if !open { fh_focus.focus(w, cx); }
                if let Some(cb) = &on_toggle { cb(!open, w, cx); }
            });
        } else {
            trigger = trigger.opacity(0.5);
        }

        let on_esc = self.on_open_change.clone();
        let mut root = div().id(self.id.clone()).relative().on_key_down(move |ev: &KeyDownEvent, w, cx| {
            if open && ev.keystroke.key.eq_ignore_ascii_case("escape") {
                if let Some(cb) = &on_esc { cb(false, w, cx); }
                cx.stop_propagation();
            }
        }).child(trigger);

        let sample = if self.motion_ctx.is_reduced(cx) {
            Presence::new(self.id.clone(), open).transition(Transition::new(Duration::ZERO)).sample(window, cx)
        } else {
            let pol = Transition::new(Duration::from_millis(150)).easing(PajamasEasing::OutCubic.to_gpui_easing());
            Presence::new(self.id.clone(), open).transition(pol).sample(window, cx)
        };

        if sample.should_render() && let Some(panel_fn) = self.panel {
            let on_out = self.on_open_change.clone();
            let on_panel_esc = self.on_open_change.clone();
            let surface = div()
                .id(ElementId::NamedChild(self.id.into(), "panel".into()))
                .track_focus(&focus_handle)
                .min_w(px(self.width.min_width_px())).max_w(px(self.width.max_width_px()))
                .rounded(BorderRadius::Lg.px()).bg(colors.bg).border_1().border_color(colors.border)
                .shadow(ShadowLevel::Md.box_shadows(dark)).opacity(sample.progress).occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down_out(move |_, w, cx| {
                    if open && let Some(cb) = &on_out { cb(false, w, cx); }
                })
                .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                    if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                        if let Some(cb) = &on_panel_esc { cb(false, w, cx); }
                        cx.stop_propagation();
                    }
                })
                .child(panel_fn(window, cx));

            let positioned = Positioner::side(trigger_bounds)
                .align(self.align).offset(px(4.0)).margin(px(8.0)).occlude()
                .on_position(|_: ResolvedPosition| {})
                .child(surface);
            root = root.child(deferred(positioned).with_priority(25));
        }

        root.into_any_element()
    }
}
