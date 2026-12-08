//! Pajamas `GlToggle` (`36x20px`, `16px` thumb, `toggle.switch.*`, centered spinner, `Role::Switch` + Space/Enter).

use std::rc::Rc;

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    div, px, AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement as _,
    KeyDownEvent, ParentElement as _, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Toggled, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, FontWeightToken, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys as k, ActivePajamasTokens as _, PajamasTokens,
};

use super::{child_id, keyed_focus_handle};

/// Label placement relative to the toggle switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlToggleLabelPosition {
    #[default]
    Top,
    Left,
    Hidden,
}

type ToggleCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Pajamas accessible toggle switch (`36x20px`, `16px` thumb, `200ms OutCubic`, `Role::Switch`).
#[derive(Clone)]
pub struct GlToggle {
    id: ElementId,
    label: SharedString,
    help: Option<SharedString>,
    checked: bool,
    disabled: bool,
    is_loading: bool,
    label_position: GlToggleLabelPosition,
    focus_handle: Option<FocusHandle>,
    motion_ctx: MotionContext,
    on_change: Option<ToggleCb>,
}

impl GlToggle {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            id: id.into(), label: label.into(), help: None, checked, disabled: false,
            is_loading: false, label_position: GlToggleLabelPosition::Top, focus_handle: None,
            motion_ctx: MotionContext::system(), on_change: None,
        }
    }

    pub fn help(mut self, text: impl Into<SharedString>) -> Self { self.help = Some(text.into()); self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn is_loading(mut self, loading: bool) -> Self { self.is_loading = loading; self }
    pub fn label_position(mut self, pos: GlToggleLabelPosition) -> Self { self.label_position = pos; self }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }
    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn render(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let tk = |key: &str| require_token_color(key, dark);

        let (track_bg, track_border, track_hover, track_border_hover, thumb_bg) =
            match (self.is_loading, self.disabled, self.checked) {
                (true, _, _) => {
                    let (bg, bdr) = (tk(k::TOGGLE_SWITCH_TRACK_COLOR_LOADING), tk(k::TOGGLE_SWITCH_TRACK_BORDER_COLOR_LOADING));
                    (bg, bdr, bg, bdr, tk(k::TOGGLE_SWITCH_BACKGROUND_COLOR_DISABLED))
                }
                (false, true, true) => {
                    let (bg, bdr) = (tk(k::TOGGLE_SWITCH_TRACK_COLOR_CHECKED_DISABLED), tk(k::TOGGLE_SWITCH_TRACK_BORDER_COLOR_CHECKED_DISABLED));
                    (bg, bdr, bg, bdr, tk(k::TOGGLE_SWITCH_BACKGROUND_COLOR_CHECKED_DISABLED))
                }
                (false, true, false) => {
                    let (bg, bdr) = (tk(k::TOGGLE_SWITCH_TRACK_COLOR_UNCHECKED_DISABLED), tk(k::TOGGLE_SWITCH_TRACK_BORDER_COLOR_UNCHECKED_DISABLED));
                    (bg, bdr, bg, bdr, tk(k::TOGGLE_SWITCH_BACKGROUND_COLOR_UNCHECKED_DISABLED))
                }
                (false, false, true) => (
                    tk(k::TOGGLE_SWITCH_TRACK_COLOR_CHECKED_DEFAULT),
                    tk(k::TOGGLE_SWITCH_TRACK_BORDER_COLOR_CHECKED_DEFAULT),
                    tk(k::TOGGLE_SWITCH_TRACK_COLOR_CHECKED_HOVER),
                    tk(k::TOGGLE_SWITCH_TRACK_BORDER_COLOR_CHECKED_HOVER),
                    tk(k::TOGGLE_SWITCH_BACKGROUND_COLOR_CHECKED_DEFAULT),
                ),
                (false, false, false) => (
                    tk(k::TOGGLE_SWITCH_TRACK_COLOR_UNCHECKED_DEFAULT),
                    tk(k::TOGGLE_SWITCH_TRACK_BORDER_COLOR_UNCHECKED_DEFAULT),
                    tk(k::TOGGLE_SWITCH_TRACK_COLOR_UNCHECKED_HOVER),
                    tk(k::TOGGLE_SWITCH_TRACK_BORDER_COLOR_UNCHECKED_HOVER),
                    tk(k::TOGGLE_SWITCH_BACKGROUND_COLOR_UNCHECKED_DEFAULT),
                ),
            };

        let target = if self.checked { 1.0_f32 } else { 0.0_f32 };
        let slide = if self.motion_ctx.is_reduced(cx) {
            target
        } else {
            let policy = Transition::new(DurationToken::Medium.duration())
                .easing(PajamasEasing::OutCubic.to_gpui_easing())
                .reduced_motion(ReducedMotion::Finish);
            transition(self.id.clone(), target, policy, window, cx)
        };

        let fh = keyed_focus_handle(&self.id, "fh", self.focus_handle.take(), window, cx);

        // 36x20px bordered track -> 34x18px inner box; 16x16px thumb travels 1px..=17px (symmetric 1px inner gap).
        let thumb_offset = 1.0 + slide * 16.0;
        let mut track = div()
            .id(self.id.clone())
            .role(Role::Switch)
            .aria_label(self.label.clone())
            .aria_toggled(if self.checked { Toggled::True } else { Toggled::False })
            .track_focus(&fh)
            .focus(move |s| s.shadow(FocusRing::shadows(dark)))
            .relative()
            .w(px(36.0))
            .h(px(20.0))
            .rounded(BorderRadius::Full.px())
            .bg(track_bg)
            .border_1()
            .border_color(track_border)
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center();

        if self.is_loading {
            track = track.child(GlLoadingIcon::new(child_id(&self.id, "spin")).size(GlLoadingSize::Sm).render(cx));
        } else {
            // Pajamas Web hides icons inside the thumb outside forced-colors mode.
            track = track.child(
                div().absolute().top(px(1.0)).left(px(thumb_offset)).size(px(16.0))
                    .rounded(BorderRadius::Full.px()).bg(thumb_bg),
            );
        }

        if !self.disabled && !self.is_loading {
            let next_val = !self.checked;
            track = track
                .cursor_pointer()
                .hover(move |s| s.bg(track_hover).border_color(track_border_hover));
            if let Some(cb) = self.on_change {
                let cb_key = cb.clone();
                track = track
                    .on_click(move |_, w, cx| cb(next_val, w, cx))
                    .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                        if matches!(ev.keystroke.key.as_str(), "space" | "enter") {
                            cb_key(next_val, w, cx);
                            cx.stop_propagation();
                        }
                    });
            }
        }

        let label_el = (self.label_position != GlToggleLabelPosition::Hidden).then(|| {
            div()
                .text_size(TypeScale::S300.px())
                .font_weight(FontWeightToken::Bold.weight())
                .text_color(t.text_strong.hsla())
                .child(self.label)
        });
        let help_el = self.help.map(|help| {
            div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(help)
        });

        let main_row = match self.label_position {
            GlToggleLabelPosition::Left => div().flex().flex_row().items_center().gap(px(SpacingScale::S3)).children(label_el).child(track),
            GlToggleLabelPosition::Top => div().flex().flex_col().gap(px(SpacingScale::S2)).children(label_el).child(track),
            GlToggleLabelPosition::Hidden => div().flex().child(track),
        };
        div().flex().flex_col().gap(px(SpacingScale::S2)).child(main_row).children(help_el).into_any_element()
    }
}
