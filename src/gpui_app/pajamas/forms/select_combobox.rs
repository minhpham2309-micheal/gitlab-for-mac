//! Pajamas `GlFormSelect` (wrapping `gpui_kit::component::select`) & `GlFormCombobox`.

use std::rc::Rc;

use gpui_kit::{
    component::{
        input::{Input, InputState},
        select::{SearchableVec, Select, SelectItem, SelectState},
        IndexPath, Sizable as _,
    },
    div, px, AnyElement, App, AppContext as _, ElementId, Entity, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::{FormControlColors, FormInputWidth, ValidationState};

type PickCb = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Select option implementing `gpui_kit::component::select::SelectItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlSelectOption {
    pub value: SharedString,
    pub label: SharedString,
    pub disabled: bool,
}

impl GlSelectOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { value: value.into(), label: label.into(), disabled: false }
    }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
}

impl SelectItem for GlSelectOption {
    type Value = SharedString;
    fn title(&self) -> SharedString { self.label.clone() }
    fn value(&self) -> &Self::Value { &self.value }
}

/// Pajamas styled dropdown select wrapping `gpui_kit::component::select::Select`.
pub struct GlFormSelect {
    id: ElementId,
    state: Entity<SelectState<SearchableVec<GlSelectOption>>>,
    placeholder: SharedString,
    width: FormInputWidth,
    validation: ValidationState,
    disabled: bool,
    cleanable: bool,
}

impl GlFormSelect {
    /// Construct a `SelectState` initialized with `options` and optional initial index.
    pub fn new_state(
        options: Vec<GlSelectOption>,
        selected_row: Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<SelectState<SearchableVec<GlSelectOption>>> {
        let ix = selected_row.map(IndexPath::new);
        cx.new(|cx| SelectState::new(SearchableVec::new(options), ix, window, cx))
    }

    pub fn new(id: impl Into<ElementId>, state: Entity<SelectState<SearchableVec<GlSelectOption>>>) -> Self {
        Self {
            id: id.into(), state, placeholder: "Select...".into(),
            width: FormInputWidth::Full, validation: ValidationState::Neutral,
            disabled: false, cleanable: false,
        }
    }
    pub fn placeholder(mut self, p: impl Into<SharedString>) -> Self { self.placeholder = p.into(); self }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn cleanable(mut self, c: bool) -> Self { self.cleanable = c; self }

    pub fn render(self, cx: &App) -> AnyElement {
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        let mut wrap = div()
            .id(self.id.clone()).rounded(BorderRadius::Md.px())
            .border_1().border_color(c.border_for(self.validation));
        wrap = match self.width.fixed_px() { Some(w) => wrap.w(w), None => wrap.w_full() };
        wrap.child(
            Select::new(&self.state)
                .id(ElementId::NamedChild(self.id.into(), "sel".into()))
                .placeholder(self.placeholder)
                .disabled(self.disabled)
                .cleanable(self.cleanable)
                .appearance(false)
                .small(),
        )
        .into_any_element()
    }
}

/// Pajamas free-text combobox allowing arbitrary custom text alongside filtered suggestions.
pub struct GlFormCombobox {
    id: ElementId,
    input: Entity<InputState>,
    suggestions: Vec<SharedString>,
    width: FormInputWidth,
    validation: ValidationState,
    disabled: bool,
    on_select: Option<PickCb>,
}

impl GlFormCombobox {
    pub fn new(id: impl Into<ElementId>, input: Entity<InputState>, suggestions: Vec<SharedString>) -> Self {
        Self {
            id: id.into(), input, suggestions, width: FormInputWidth::Full,
            validation: ValidationState::Neutral, disabled: false, on_select: None,
        }
    }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn on_select(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let c = FormControlColors::resolve(dark);
        let open_id = ElementId::NamedChild(self.id.clone().into(), "cb-open".into());
        let open_state = window.use_keyed_state(open_id, cx, |_, _| false);
        let is_open = *open_state.read(cx) && !self.disabled;
        let query = self.input.read(cx).value().to_string();
        let q_low = query.trim().to_ascii_lowercase();
        let matches: Vec<SharedString> = self
            .suggestions
            .into_iter()
            .filter(|s| q_low.is_empty() || s.to_ascii_lowercase().contains(&q_low))
            .collect();

        let st_open = open_state.clone();
        let st_esc = open_state.clone();
        let mut wrap = div()
            .id(self.id.clone()).relative().flex().flex_col()
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key.eq_ignore_ascii_case("escape") && *st_esc.read(cx) {
                    st_esc.update(cx, |o, cx| { *o = false; cx.notify(); });
                    cx.stop_propagation();
                }
            });
        wrap = match self.width.fixed_px() { Some(w) => wrap.w(w), None => wrap.w_full() };

        wrap = wrap.child(
            div()
                .id(ElementId::NamedChild(self.id.clone().into(), "box".into()))
                .px(px(SpacingScale::S2)).py(px(1.0)).rounded(BorderRadius::Md.px())
                .border_1().border_color(c.border_for(self.validation))
                .bg(if self.disabled { c.bg_disabled } else { c.bg })
                .on_click(move |_, _, cx| st_open.update(cx, |o, cx| { *o = true; cx.notify(); }))
                .child(Input::new(&self.input).appearance(false).bordered(false).small().disabled(self.disabled)),
        );

        if is_open && !matches.is_empty() {
            let mut pop = div()
                .absolute().top_full().left_0().right_0().mt(px(4.0)).py(px(SpacingScale::S1))
                .rounded(BorderRadius::Lg.px()).bg(t.bg_overlap.hsla())
                .border_1().border_color(t.border_default.hsla()).shadow(ShadowLevel::Md.box_shadows(dark))
                .flex().flex_col().max_h(px(200.0)).overflow_hidden();
            for (ix, item) in matches.into_iter().enumerate() {
                let (val, inp, st_c, cb) = (item.clone(), self.input.clone(), open_state.clone(), self.on_select.clone());
                pop = pop.child(
                    div()
                        .id(ElementId::NamedChild(self.id.clone().into(), format!("opt-{ix}").into()))
                        .px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).cursor_pointer()
                        .text_size(TypeScale::S200.px()).text_color(t.text_default.hsla())
                        .hover(move |s| s.bg(t.bg_subtle.hsla())).child(item)
                        .on_click(move |_, w, cx| {
                            inp.update(cx, |s, cx| s.set_value(val.clone(), w, cx));
                            st_c.update(cx, |o, cx| { *o = false; cx.notify(); });
                            if let Some(cb) = &cb { cb(&val, w, cx); }
                        }),
                );
            }
            wrap = wrap.child(pop);
        }
        wrap.into_any_element()
    }
}
