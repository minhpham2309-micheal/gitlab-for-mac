//! Secret-safe `GlFormPasswordInput` with masked default, redacted `Debug`, `clear`,
//! `readonly` reveal-without-mutation, and disabled-safe `GlButton` eye toggle.

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;

use gpui_kit::{
    component::{
        input::{Input, InputState},
        FocusableExt as _, Sizable as _,
    },
    div, px, AnyElement, App, AppContext as _, ElementId, Entity, Focusable as _,
    InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{GlButton, GlButtonCategory, GlButtonSize};
use crate::gpui_app::pajamas::foundations::{SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::{apply_control_frame, ControlFrameOpts, FormControlColors, FormInputWidth, ValidationState};

/// Secret-safe password/token input masked by default, with eye toggle, redacted `Debug`, and `clear`.
pub struct GlFormPasswordInput {
    id: ElementId,
    state: Entity<InputState>,
    width: FormInputWidth,
    validation: ValidationState,
    disabled: bool,
    readonly: bool,
    initial_visibility: bool,
}

impl fmt::Debug for GlFormPasswordInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GlFormPasswordInput")
            .field("id", &self.id)
            .field("value", &"[REDACTED]")
            .field("disabled", &self.disabled)
            .field("readonly", &self.readonly)
            .finish()
    }
}

impl GlFormPasswordInput {
    pub fn new_masked_state(placeholder: &str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
        Self::new_state_with_visibility(placeholder, false, window, cx)
    }

    pub fn new_state_with_visibility(
        placeholder: &str, visible: bool, window: &mut Window, cx: &mut App,
    ) -> Entity<InputState> {
        cx.new(|cx| InputState::new(window, cx).placeholder(placeholder.to_string()).masked(!visible))
    }

    /// Clear any held secret text and re-enable masking (call on sign-in submit or `HostChanged`).
    pub fn clear(state: &Entity<InputState>, window: &mut Window, cx: &mut App) {
        state.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.set_masked(true, window, cx);
        });
    }

    pub fn new(id: impl Into<ElementId>, state: Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state,
            width: FormInputWidth::Full,
            validation: ValidationState::Neutral,
            disabled: false,
            readonly: false,
            initial_visibility: false,
        }
    }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn readonly(mut self, r: bool) -> Self { self.readonly = r; self }
    pub fn initial_visibility(mut self, visible: bool) -> Self {
        self.initial_visibility = visible;
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let c = FormControlColors::resolve(dark);
        // Derive visibility straight from InputState so external `clear()` stays in sync.
        let init_cell = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "init-vis-sync".into()), cx,
            |_, _| Rc::new(Cell::new(false)),
        ).read(cx).clone();
        let is_masked = self.state.read(cx).presentation().is_masked();
        if !init_cell.replace(true) && is_masked != !self.initial_visibility {
            let (st_sync, want_masked) = (self.state.clone(), !self.initial_visibility);
            window.defer(cx, move |w, cx| {
                st_sync.update(cx, |s, cx| s.set_masked(want_masked, w, cx));
            });
        }
        let revealed = !is_masked;
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let (st_tog, is_disabled) = (self.state.clone(), self.disabled);
        let icon_name = if revealed { "eye-slash" } else { "eye" };
        let toggle_label = if revealed { "Hide password" } else { "Show password" };

        let wrap = self.width.apply_max_width(apply_control_frame(
            div()
                .id(self.id.clone())
                .h(px(32.0))
                .flex()
                .items_center()
                .gap(px(SpacingScale::S1))
                .pl(px(SpacingScale::S4))
                .pr(px(SpacingScale::S1))
                .text_size(TypeScale::S300.px()),
            c,
            ControlFrameOpts {
                dark,
                validation: self.validation,
                disabled: self.disabled,
                readonly: self.readonly,
                focused,
                borderless: false,
            },
        ));

        let toggle_btn = GlButton::new(ElementId::NamedChild(self.id.into(), "eye".into()))
            .icon(icon_name)
            .category(GlButtonCategory::Tertiary)
            .size(GlButtonSize::Small)
            .disabled(self.disabled)
            .tooltip(toggle_label)
            .aria_label(toggle_label)
            .on_click(move |_, w, cx| {
                if is_disabled {
                    return;
                }
                st_tog.update(cx, |s, cx| {
                    let next_masked = !s.presentation().is_masked();
                    s.set_masked(next_masked, w, cx);
                });
            })
            .render(cx);

        wrap.child(
            div().flex_1().min_w_0().child(
                Input::new(&self.state)
                    .appearance(false)
                    .bordered(false)
                    .focus_ring(false)
                    .px_0()
                    .small()
                    .disabled(self.disabled)
                    .readonly(self.readonly),
            ),
        )
        .child(toggle_btn)
        .into_any_element()
    }
}
