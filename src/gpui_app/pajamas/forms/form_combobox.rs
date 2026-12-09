//! Pajamas `GlFormCombobox` — free-text combobox with `ArrowUp`/`ArrowDown`/`Enter`/`Escape`
//! keyboard selection, deferred `Positioner` popup, click-outside dismiss, and `312px` scroll.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    base::{Placement, Positioner},
    component::{
        input::{Input, InputState},
        FocusableExt as _, Sizable as _,
    },
    deferred, div, px, AnyElement, App, Bounds, ElementId, Entity, Focusable as _,
    InteractiveElement as _, IntoElement as _, KeyDownEvent, MouseDownEvent, ParentElement as _,
    Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, ShadowLevel, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _};

use super::{apply_control_frame, ControlFrameOpts, FormControlColors, FormInputWidth, ValidationState};

type PickCb = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

fn commit_pick(
    val: &SharedString,
    input: &Entity<InputState>,
    open_state: &Entity<bool>,
    on_select: &Option<PickCb>,
    window: &mut Window,
    cx: &mut App,
) {
    input.update(cx, |s, cx| s.set_value(val.clone(), window, cx));
    open_state.update(cx, |o, cx| { *o = false; cx.notify(); });
    if let Some(cb) = on_select {
        cb(val, window, cx);
    }
}

/// Pajamas free-text combobox allowing arbitrary text alongside keyboard-navigable suggestions.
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
        let child_id = |s: &str| ElementId::NamedChild(self.id.clone().into(), SharedString::from(s.to_string()));
        let open_state = window.use_keyed_state(child_id("cb-open"), cx, |_, _| false);
        let hi_state = window.use_keyed_state(child_id("cb-hi"), cx, |_, _| 0usize);
        let bounds_st = window.use_keyed_state(child_id("cb-bounds"), cx, |_, _| Rc::new(Cell::new(Bounds::<Pixels>::default())));
        let bounds_cell = bounds_st.read(cx).clone();

        let q_low = self.input.read(cx).value().trim().to_ascii_lowercase();
        let has_query = !q_low.is_empty();
        let matches: Vec<SharedString> = if has_query {
            self.suggestions.into_iter().filter(|s| s.to_ascii_lowercase().contains(&q_low)).collect()
        } else {
            Vec::new()
        };
        let is_open = *open_state.read(cx) && !self.disabled && has_query && !matches.is_empty();
        let hi = (*hi_state.read(cx)).min(matches.len().saturating_sub(1));
        let focused = !self.disabled && self.input.read(cx).focus_handle(cx).is_focused(window);

        let (st_open, st_key, hi_key) = (open_state.clone(), open_state.clone(), hi_state.clone());
        let (matches_key, inp_key, cb_key, dis_key, dis_click) = (
            matches.clone(), self.input.clone(), self.on_select.clone(), self.disabled, self.disabled,
        );
        let mut wrap = self.width.apply_max_width(
            div().id(self.id.clone()).flex().flex_col().on_key_down(move |ev: &KeyDownEvent, w, cx| {
                let m = &ev.keystroke.modifiers;
                if dis_key || m.platform || m.control || m.alt { return; }
                let k = ev.keystroke.key.as_str();
                let is_visible = *st_key.read(cx) && !matches_key.is_empty();
                if k.eq_ignore_ascii_case("escape") {
                    if is_visible {
                        st_key.update(cx, |o, cx| { *o = false; cx.notify(); });
                        cx.stop_propagation();
                    }
                } else if (k.eq_ignore_ascii_case("down") || k.eq_ignore_ascii_case("up")) && !matches_key.is_empty() {
                    let len = matches_key.len();
                    let down = k.eq_ignore_ascii_case("down");
                    if !is_visible {
                        st_key.update(cx, |o, cx| { *o = true; cx.notify(); });
                        hi_key.update(cx, |i, cx| { *i = if down { 0 } else { len - 1 }; cx.notify(); });
                    } else {
                        let step = if down { 1 } else { len - 1 };
                        hi_key.update(cx, |i, cx| { *i = ((*i).min(len - 1) + step) % len; cx.notify(); });
                    }
                    cx.stop_propagation();
                } else if k.eq_ignore_ascii_case("enter") {
                    if is_visible {
                        let pick_ix = (*hi_key.read(cx)).min(matches_key.len() - 1);
                        commit_pick(&matches_key[pick_ix], &inp_key, &st_key, &cb_key, w, cx);
                        cx.stop_propagation();
                    }
                } else if ev.keystroke.key_char.is_some()
                    || k.eq_ignore_ascii_case("backspace")
                    || k.eq_ignore_ascii_case("delete")
                {
                    st_key.update(cx, |o, cx| { *o = true; cx.notify(); });
                    hi_key.update(cx, |i, _| *i = 0);
                }
            }),
        );

        let b_track = bounds_cell.clone();
        let trigger_box = apply_control_frame(
            div().id(child_id("box")).h(px(32.0)).flex().items_center().px(px(SpacingScale::S4))
                .text_size(TypeScale::S300.px()),
            c,
            ControlFrameOpts { dark, validation: self.validation, disabled: self.disabled, focused, ..Default::default() },
        )
        .on_click(move |_, _, cx| {
            if !dis_click { st_open.update(cx, |o, cx| { *o = true; cx.notify(); }); }
        })
        .child(div().flex_1().min_w_0().child(
            Input::new(&self.input).appearance(false).bordered(false).focus_ring(false).px_0().small().disabled(self.disabled),
        ));
        wrap = wrap.child(div().w_full().on_children_prepainted(move |bs, _, _| {
            if let Some(b) = bs.first() { b_track.set(*b); }
        }).child(trigger_box));

        if is_open {
            let panel_bg = require_token_color(k::DROPDOWN_BACKGROUND_COLOR, dark);
            let hover_bg = require_token_color(k::DROPDOWN_OPTION_BACKGROUND_COLOR_UNSELECTED_HOVER, dark);
            let sel_bg = require_token_color(k::DROPDOWN_OPTION_BACKGROUND_COLOR_SELECTED_DEFAULT, dark);
            let trigger_bounds = bounds_cell.get();
            let (st_out, b_out) = (open_state.clone(), bounds_cell);
            let mut pop = div()
                .id(child_id("pop")).w(trigger_bounds.size.width.max(px(200.0))).py(px(SpacingScale::S1))
                .rounded(BorderRadius::Lg.px()).bg(panel_bg).shadow(ShadowLevel::Md.box_shadows(dark))
                .flex().flex_col().max_h(px(312.0)).overflow_y_scroll()
                .on_mouse_down_out(move |ev: &MouseDownEvent, _, cx| {
                    if !b_out.get().contains(&ev.position) {
                        st_out.update(cx, |o, cx| { *o = false; cx.notify(); });
                    }
                });
            for (ix, item) in matches.into_iter().enumerate() {
                let (val, inp, st_c, cb) = (item.clone(), self.input.clone(), open_state.clone(), self.on_select.clone());
                let mut row = div()
                    .id(child_id(&format!("opt-{ix}"))).px(px(SpacingScale::S4)).py(px(SpacingScale::S3))
                    .cursor_pointer().text_size(TypeScale::S300.px()).text_color(t.text_default.hsla())
                    .hover(move |s| s.bg(hover_bg)).child(item)
                    .on_click(move |_, w, cx| commit_pick(&val, &inp, &st_c, &cb, w, cx));
                if ix == hi { row = row.bg(sel_bg); }
                pop = pop.child(row);
            }
            wrap = wrap.child(
                deferred(Positioner::side(trigger_bounds).placement(Placement::Bottom).offset(px(4.0)).child(pop))
                    .with_priority(100),
            );
        }
        wrap.into_any_element()
    }
}
