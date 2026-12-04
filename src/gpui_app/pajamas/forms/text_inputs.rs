//! Pajamas `GlFormInput`, `GlFormTextarea`, `GlFormPasswordInput` (redacted `Debug` + `clear`),
//! and `GlFormCharacterCount`.

use std::fmt;
use std::rc::Rc;

use gpui_kit::{
    component::{input::{Input, InputState, Textarea, TextareaState}, Sizable as _},
    div, px, AnyElement, App, AppContext as _, ElementId, Entity, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, Window,
};

use crate::gpui_app::fonts::GITLAB_MONO_FONT;
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::{FormControlColors, FormInputWidth, ValidationState};

type SubmitCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Pajamas single-line text input wrapping `gpui_kit::component::input::Input`.
pub struct GlFormInput {
    id: ElementId,
    state: Entity<InputState>,
    width: FormInputWidth,
    validation: ValidationState,
    monospace: bool,
    disabled: bool,
    readonly: bool,
}

impl GlFormInput {
    pub fn new(id: impl Into<ElementId>, state: Entity<InputState>) -> Self {
        Self { id: id.into(), state, width: FormInputWidth::Full, validation: ValidationState::Neutral, monospace: false, disabled: false, readonly: false }
    }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn monospace(mut self, m: bool) -> Self { self.monospace = m; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn readonly(mut self, r: bool) -> Self { self.readonly = r; self }

    pub fn render(self, cx: &App) -> AnyElement {
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        let bg = if self.disabled { c.bg_disabled } else if self.readonly { c.bg_readonly } else { c.bg };
        let mut wrap = div()
            .id(self.id).px(px(SpacingScale::S2)).py(px(1.0)).rounded(BorderRadius::Md.px())
            .border_1().border_color(c.border_for(self.validation)).bg(bg);
        wrap = match self.width.fixed_px() { Some(w) => wrap.w(w), None => wrap.w_full() };
        if self.monospace { wrap = wrap.font_family(GITLAB_MONO_FONT); }
        wrap.child(Input::new(&self.state).appearance(false).bordered(false).small().disabled(self.disabled).readonly(self.readonly))
            .into_any_element()
    }
}

/// Pajamas multi-line textarea wrapping `gpui_kit::component::input::Textarea` with `Cmd+Enter` submit.
pub struct GlFormTextarea {
    id: ElementId,
    state: Entity<TextareaState>,
    height_px: f32,
    validation: ValidationState,
    monospace: bool,
    disabled: bool,
    readonly: bool,
    on_cmd_enter: Option<SubmitCb>,
}

impl GlFormTextarea {
    pub fn new(id: impl Into<ElementId>, state: Entity<TextareaState>) -> Self {
        Self { id: id.into(), state, height_px: 108.0, validation: ValidationState::Neutral, monospace: false, disabled: false, readonly: false, on_cmd_enter: None }
    }
    pub fn height(mut self, h_px: f32) -> Self { self.height_px = h_px.max(48.0); self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn monospace(mut self, m: bool) -> Self { self.monospace = m; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn readonly(mut self, r: bool) -> Self { self.readonly = r; self }
    pub fn on_cmd_enter(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cmd_enter = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        let bg = if self.disabled { c.bg_disabled } else if self.readonly { c.bg_readonly } else { c.bg };
        let on_sub = self.on_cmd_enter;
        let mut wrap = div()
            .id(self.id).w_full().p(px(SpacingScale::S2)).rounded(BorderRadius::Md.px())
            .border_1().border_color(c.border_for(self.validation)).bg(bg)
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key.eq_ignore_ascii_case("enter")
                    && (ev.keystroke.modifiers.platform || ev.keystroke.modifiers.control)
                    && let Some(cb) = &on_sub
                {
                    cb(w, cx);
                    cx.stop_propagation();
                }
            });
        if self.monospace { wrap = wrap.font_family(GITLAB_MONO_FONT); }
        wrap.child(Textarea::new(&self.state).h(px(self.height_px)).appearance(false).bordered(false).disabled(self.disabled).readonly(self.readonly))
            .into_any_element()
    }
}

/// Secret-safe password/token input masked by default, with eye toggle, redacted `Debug`, and `clear`.
pub struct GlFormPasswordInput {
    id: ElementId,
    state: Entity<InputState>,
    width: FormInputWidth,
    validation: ValidationState,
    disabled: bool,
}

impl fmt::Debug for GlFormPasswordInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GlFormPasswordInput").field("id", &self.id).field("value", &"[REDACTED]").field("disabled", &self.disabled).finish()
    }
}

impl GlFormPasswordInput {
    pub fn new_masked_state(placeholder: &str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
        cx.new(|cx| InputState::new(window, cx).placeholder(placeholder.to_string()).masked(true))
    }

    /// Clear any held secret text and re-enable masking (call on sign-in submit or `HostChanged`).
    pub fn clear(state: &Entity<InputState>, window: &mut Window, cx: &mut App) {
        state.update(cx, |s, cx| { s.set_value("", window, cx); s.set_masked(true, window, cx); });
    }

    pub fn new(id: impl Into<ElementId>, state: Entity<InputState>) -> Self {
        Self { id: id.into(), state, width: FormInputWidth::Full, validation: ValidationState::Neutral, disabled: false }
    }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        let rev_id = ElementId::NamedChild(self.id.clone().into(), "revealed".into());
        let rev_state = window.use_keyed_state(rev_id, cx, |_, _| false);
        let revealed = *rev_state.read(cx);
        let (st_tog, rev_tog) = (self.state.clone(), rev_state);
        let icon_name = if revealed { "eye-slash" } else { "eye" };

        let mut wrap = div()
            .id(self.id.clone()).flex().items_center().gap(px(SpacingScale::S1))
            .px(px(SpacingScale::S2)).py(px(1.0)).rounded(BorderRadius::Md.px())
            .border_1().border_color(c.border_for(self.validation))
            .bg(if self.disabled { c.bg_disabled } else { c.bg });
        wrap = match self.width.fixed_px() { Some(w) => wrap.w(w), None => wrap.w_full() };

        wrap.child(div().flex_1().min_w_0().child(
            Input::new(&self.state).appearance(false).bordered(false).small().disabled(self.disabled),
        ))
        .child(
            div().id(ElementId::NamedChild(self.id.into(), "eye".into()))
                .p(px(SpacingScale::S1)).rounded(BorderRadius::Sm.px()).cursor_pointer()
                .hover(move |s| s.bg(t.bg_subtle.hsla()))
                .child(GlIcon::new(icon_name).size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
                .on_click(move |_, w, cx| {
                    let next = !*rev_tog.read(cx);
                    rev_tog.update(cx, |r, cx| { *r = next; cx.notify(); });
                    st_tog.update(cx, |s, cx| s.set_masked(!next, w, cx));
                }),
        )
        .into_any_element()
    }
}

/// Format Pajamas character counter message and whether the limit is exceeded.
pub fn format_character_count(current_chars: usize, max_chars: usize) -> (String, bool) {
    if current_chars <= max_chars {
        let rem = max_chars - current_chars;
        (format!("{rem} {} remaining", if rem == 1 { "character" } else { "characters" }), false)
    } else {
        let over = current_chars - max_chars;
        (format!("{over} {} over limit", if over == 1 { "character" } else { "characters" }), true)
    }
}

/// Live Pajamas character counter displayed below text inputs/textareas.
pub struct GlFormCharacterCount { current_chars: usize, max_chars: usize }

impl GlFormCharacterCount {
    pub fn new(text: &str, max_chars: usize) -> Self { Self { current_chars: text.chars().count(), max_chars } }
    pub fn render(self, cx: &App) -> AnyElement {
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        let (msg, over) = format_character_count(self.current_chars, self.max_chars);
        div().text_size(TypeScale::S100.px())
            .text_color(if over { c.danger_text } else { cx.pajamas().text_subtle.hsla() })
            .child(msg).into_any_element()
    }
}
