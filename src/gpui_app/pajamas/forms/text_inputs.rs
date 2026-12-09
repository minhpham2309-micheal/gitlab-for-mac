//! Pajamas `GlFormInput`, `GlFormTextarea`, and `GlFormCharacterCount`.

use std::rc::Rc;

use gpui_kit::{
    component::{
        input::{Input, InputState, Textarea, TextareaState},
        FocusableExt as _, Sizable as _,
    },
    div, px, AnyElement, App, ElementId, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, RenderOnce, Styled as _, Window,
};

use crate::gpui_app::fonts::GITLAB_MONO_FONT;
use crate::gpui_app::pajamas::foundations::{SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::{apply_control_frame, ControlFrameOpts, FormControlColors, FormInputWidth, ValidationState};

type SubmitCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Pajamas single-line text input (`32px` height, `8px` radius, `14px` text, `FocusRing`).
#[derive(IntoElement)]
pub struct GlFormInput {
    id: ElementId,
    state: Entity<InputState>,
    width: FormInputWidth,
    validation: ValidationState,
    monospace: bool,
    disabled: bool,
    readonly: bool,
    borderless: bool,
}

impl GlFormInput {
    pub fn new(id: impl Into<ElementId>, state: Entity<InputState>) -> Self {
        Self {
            id: id.into(), state, width: FormInputWidth::Full, validation: ValidationState::Neutral,
            monospace: false, disabled: false, readonly: false, borderless: false,
        }
    }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn monospace(mut self, m: bool) -> Self { self.monospace = m; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn readonly(mut self, r: bool) -> Self { self.readonly = r; self }
    pub fn borderless(mut self, b: bool) -> Self { self.borderless = b; self }
    pub fn render(self, _cx: &App) -> AnyElement { self.into_any_element() }
}

impl RenderOnce for GlFormInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.pajamas_is_dark();
        let c = FormControlColors::resolve(dark);
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let opts = ControlFrameOpts {
            dark, validation: self.validation, disabled: self.disabled,
            readonly: self.readonly, focused, borderless: self.borderless,
        };
        let mut wrap = self.width.apply_max_width(apply_control_frame(
            div().id(self.id).h(px(32.0)).flex().items_center().px(px(SpacingScale::S4))
                .text_size(TypeScale::S300.px()),
            c,
            opts,
        ));
        if self.monospace {
            wrap = wrap.font_family(GITLAB_MONO_FONT);
        }
        wrap.child(div().flex_1().min_w_0().child(
            Input::new(&self.state).appearance(false).bordered(false).focus_ring(false).px_0().small()
                .disabled(self.disabled).readonly(self.readonly),
        ))
    }
}

/// Pajamas multi-line textarea with `Cmd+Enter` submit, `.rows(...)`, and optional character counter.
#[derive(IntoElement)]
pub struct GlFormTextarea {
    id: ElementId,
    state: Entity<TextareaState>,
    height_px: f32,
    validation: ValidationState,
    monospace: bool,
    disabled: bool,
    readonly: bool,
    character_count_limit: Option<usize>,
    on_cmd_enter: Option<SubmitCb>,
}

impl GlFormTextarea {
    pub fn new(id: impl Into<ElementId>, state: Entity<TextareaState>) -> Self {
        Self {
            id: id.into(), state, height_px: 108.0, validation: ValidationState::Neutral,
            monospace: false, disabled: false, readonly: false,
            character_count_limit: None, on_cmd_enter: None,
        }
    }
    pub fn height(mut self, h_px: f32) -> Self { self.height_px = h_px.max(48.0); self }
    pub fn rows(mut self, rows: usize) -> Self {
        self.height_px = ((rows.max(2) as f32) * 20.0 + 16.0).max(48.0); self
    }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn monospace(mut self, m: bool) -> Self { self.monospace = m; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn readonly(mut self, r: bool) -> Self { self.readonly = r; self }
    pub fn character_count_limit(mut self, limit: usize) -> Self {
        self.character_count_limit = Some(limit); self
    }
    pub fn on_cmd_enter(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cmd_enter = Some(Rc::new(f)); self
    }
    pub fn render(self, _cx: &App) -> AnyElement { self.into_any_element() }
}

impl RenderOnce for GlFormTextarea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.pajamas_is_dark();
        let c = FormControlColors::resolve(dark);
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let opts = ControlFrameOpts {
            dark, validation: self.validation, disabled: self.disabled,
            readonly: self.readonly, focused, borderless: false,
        };
        let mut wrap = apply_control_frame(
            div().id(self.id).w_full().px(px(SpacingScale::S4)).py(px(SpacingScale::S3))
                .text_size(TypeScale::S300.px()),
            c,
            opts,
        );
        if let Some(cb) = self.on_cmd_enter {
            wrap = wrap.on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key.eq_ignore_ascii_case("enter")
                    && (ev.keystroke.modifiers.platform || ev.keystroke.modifiers.control)
                {
                    cb(w, cx);
                    cx.stop_propagation();
                }
            });
        }
        if self.monospace {
            wrap = wrap.font_family(GITLAB_MONO_FONT);
        }
        let field = wrap.child(
            Textarea::new(&self.state).h(px(self.height_px)).appearance(false).bordered(false)
                .disabled(self.disabled).readonly(self.readonly),
        );
        if let Some(limit) = self.character_count_limit {
            let text = self.state.read(cx).value().to_string();
            div().w_full().flex().flex_col().gap(px(SpacingScale::S3))
                .child(field).child(GlFormCharacterCount::new(&text, limit).render(cx))
        } else {
            div().w_full().child(field)
        }
    }
}

/// Format Pajamas character counter message and whether the limit is exceeded.
pub fn format_character_count(current_chars: usize, max_chars: usize) -> (String, bool) {
    let (count, over, suffix) = if current_chars <= max_chars {
        (max_chars - current_chars, false, "remaining.")
    } else {
        (current_chars - max_chars, true, "over limit.")
    };
    let noun = if count == 1 { "character" } else { "characters" };
    (format!("{count} {noun} {suffix}"), over)
}

/// Live Pajamas character counter (`14px`, `text.color.danger` when over limit).
pub struct GlFormCharacterCount { current_chars: usize, max_chars: usize }

impl GlFormCharacterCount {
    pub fn new(text: &str, max_chars: usize) -> Self {
        Self { current_chars: text.chars().count(), max_chars }
    }
    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let (msg, over) = format_character_count(self.current_chars, self.max_chars);
        div().text_size(TypeScale::S300.px())
            .text_color(if over { t.text_danger.hsla() } else { t.text_subtle.hsla() })
            .child(msg).into_any_element()
    }
}
