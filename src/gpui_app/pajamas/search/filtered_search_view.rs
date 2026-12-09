//! Pajamas `GlFilteredSearch` bar: `8px` radius, single-line horizontal scroll,
//! `ArrowUp`/`ArrowDown`/`Enter` suggestion & operator picker, and `Positioner` menu.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    base::{Placement, Positioner},
    component::{input::{Input, InputState}, FocusableExt as _, Sizable as _},
    deferred, div, px, AnyElement, App, Bounds, ElementId, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _,
    Window,
};

use crate::gpui_app::pajamas::components::GlClearIconButton;
use crate::gpui_app::pajamas::forms::{
    apply_control_frame, ControlFrameOpts, FormControlColors, ValidationState,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::filtered_search_model::{GlFilteredSearchState, SuggestionKeyOutcome};
use super::filtered_search_suggestions::GlFilteredSearchSuggestionList;
use super::filtered_search_token::{GlFilteredSearchTerm, GlFilteredSearchToken};

type SubmitCb = Rc<dyn Fn(&GlFilteredSearchState, &mut Window, &mut App)>;

/// Pajamas tokenized filtered search query bar with suggestion menu and keyboard editing.
#[derive(IntoElement)]
pub struct GlFilteredSearch {
    id: ElementId,
    state: Entity<GlFilteredSearchState>,
    input: Entity<InputState>,
    on_submit: Option<SubmitCb>,
}

impl GlFilteredSearch {
    pub fn new(id: impl Into<ElementId>, state: Entity<GlFilteredSearchState>, input: Entity<InputState>) -> Self {
        Self { id: id.into(), state, input, on_submit: None }
    }
    pub fn on_submit(mut self, f: impl Fn(&GlFilteredSearchState, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f)); self
    }
    pub fn render(self, _cx: &mut App) -> AnyElement { self.into_any_element() }
}

impl RenderOnce for GlFilteredSearch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let c = FormControlColors::resolve(dark);
        let child_id = |name: &str| ElementId::NamedChild(self.id.clone().into(), SharedString::from(name.to_string()));
        let bounds_st = window.use_keyed_state(child_id("fs-bounds"), cx, |_, _| Rc::new(Cell::new(Bounds::<Pixels>::default())));
        let bounds_cell = bounds_st.read(cx).clone();

        let draft_val = self.input.read(cx).value().to_string();
        if self.state.read(cx).draft != draft_val {
            self.state.update(cx, |s, _| {
                s.draft = draft_val;
                s.highlighted_suggestion = 0;
                s.suggestions_open = !s.active_suggestions().is_empty();
            });
        }
        let snap = self.state.read(cx).clone();
        let has_content = !snap.tokens.is_empty() || !snap.terms.is_empty() || !snap.draft.is_empty();
        let focused = self.input.read(cx).focus_handle(cx).is_focused(window);

        let (st_keys, inp_keys, cb_keys, st_open) =
            (self.state.clone(), self.input.clone(), self.on_submit.clone(), self.state.clone());
        let mut tokens_row = div()
            .id(child_id("scroll-row")).flex_1().min_w_0().flex().items_center().gap(px(SpacingScale::S2))
            .overflow_x_scroll()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                st_open.update(cx, |s, cx| {
                    if !s.suggestions_open && !s.active_suggestions().is_empty() {
                        s.suggestions_open = true;
                        cx.notify();
                    }
                });
            })
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                handle_filtered_search_key(ev, &st_keys, &inp_keys, cb_keys.as_ref(), w, cx);
            });

        for (ix, tok) in snap.tokens.iter().enumerate() {
            let (st_rm, cb_rm) = (self.state.clone(), self.on_submit.clone());
            tokens_row = tokens_row.child(
                GlFilteredSearchToken::new(child_id(&format!("tok-{ix}")), tok.clone())
                    .on_remove(move |_, w, cx| {
                        let s = st_rm.update(cx, |s, cx| { s.remove_token(ix); cx.notify(); s.clone() });
                        if let Some(cb) = &cb_rm { cb(&s, w, cx); }
                    }).render(cx),
            );
        }
        for term in &snap.terms { tokens_row = tokens_row.child(GlFilteredSearchTerm::new(term.clone()).render(cx)); }
        tokens_row = tokens_row.child(div().flex_1().min_w(px(120.0)).child(
            Input::new(&self.input).appearance(false).bordered(false).focus_ring(false).px_0().small(),
        ));

        let border = c.border_for_state(ValidationState::Neutral, false, focused);
        let mut bar = apply_control_frame(
            div().id(self.id.clone()).relative().w_full().h(px(32.0)).flex().items_center()
                .text_size(TypeScale::S300.px()),
            c,
            ControlFrameOpts { dark, focused, ..Default::default() },
        )
        .child(div().flex_1().min_w_0().px(px(SpacingScale::S3)).flex().items_center().child(tokens_row));

        if has_content {
            let (st_clr, inp_clr, cb_clr) = (self.state.clone(), self.input.clone(), self.on_submit.clone());
            bar = bar.child(div().pr(px(SpacingScale::S1)).child(
                GlClearIconButton::new(child_id("clr-all")).on_click(move |_, w, cx| {
                    let s = st_clr.update(cx, |s, cx| { s.clear(); cx.notify(); s.clone() });
                    inp_clr.update(cx, |i, cx| i.set_value("", w, cx));
                    let fh = inp_clr.read(cx).focus_handle(cx);
                    w.focus(&fh, cx);
                    if let Some(cb) = &cb_clr { cb(&s, w, cx); }
                }).render(cx),
            ));
        }

        let (st_sub, inp_sub, cb_sub) = (self.state.clone(), self.input.clone(), self.on_submit.clone());
        bar = bar.child(
            div().id(child_id("go")).w(px(32.0)).h_full().flex_shrink_0().rounded_r(BorderRadius::Lg.px())
                .border_l_1().border_color(border).flex().items_center().justify_center().cursor_pointer()
                .hover(move |s| s.bg(t.bg_subtle.hsla()))
                .on_click(move |_, w, cx| submit_filtered_search(&st_sub, &inp_sub, cb_sub.as_ref(), w, cx))
                .child(GlIcon::new("search").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
                .test_support(),
        );

        let b_track = bounds_cell.clone();
        let mut root = div().w_full().on_children_prepainted(move |bs, _, _| {
            if let Some(b) = bs.first() { b_track.set(*b); }
        }).child(bar);

        let active_sugs = if snap.suggestions_open { snap.active_suggestions() } else { Vec::new() };
        if snap.suggestions_open && !active_sugs.is_empty() {
            let (st_pick, inp_pick, cb_pick, st_dis, st_out, b_out) = (
                self.state.clone(), self.input, self.on_submit, self.state.clone(), self.state, bounds_cell.clone(),
            );
            let list = GlFilteredSearchSuggestionList::new(child_id("sugg"), active_sugs)
                .header(snap.active_suggestion_header()).highlighted(snap.highlighted_suggestion)
                .on_pick(move |sg, w, cx| {
                    let (committed, next_draft, snap_after) = st_pick.update(cx, |s, cx| {
                        let committed = s.apply_suggestion(sg.value.as_ref());
                        cx.notify();
                        (committed, s.draft.clone(), s.clone())
                    });
                    inp_pick.update(cx, |i, cx| i.set_value(next_draft, w, cx));
                    if committed {
                        if let Some(cb) = &cb_pick { cb(&snap_after, w, cx); }
                    } else {
                        let fh = inp_pick.read(cx).focus_handle(cx);
                        w.focus(&fh, cx);
                    }
                })
                .on_dismiss(move |_, cx| st_dis.update(cx, |s, cx| { s.suggestions_open = false; cx.notify(); }))
                .on_mouse_down_out_guarded(move |ev, _, cx| {
                    if !b_out.get().contains(&ev.position) {
                        st_out.update(cx, |s, cx| { s.suggestions_open = false; cx.notify(); });
                    }
                })
                .render(cx);
            root = root.child(
                deferred(Positioner::side(bounds_cell.get()).placement(Placement::Bottom).offset(px(4.0)).child(list))
                    .with_priority(25),
            );
        }
        root
    }
}

fn handle_filtered_search_key(
    ev: &KeyDownEvent, state: &Entity<GlFilteredSearchState>, input: &Entity<InputState>,
    on_submit: Option<&SubmitCb>, window: &mut Window, cx: &mut App,
) {
    let m = &ev.keystroke.modifiers;
    if m.platform || m.control || m.alt { return; }
    let key = ev.keystroke.key.to_ascii_lowercase();
    if key == "backspace" && input.read(cx).value().is_empty() {
        if state.update(cx, |s, cx| { let ok = s.backspace_on_empty_draft(); cx.notify(); ok }) {
            let d = state.read(cx).draft.clone();
            input.update(cx, |i, cx| i.set_value(d, window, cx));
            cx.stop_propagation();
        }
        return;
    }
    let outcome = state.update(cx, |s, cx| {
        let res = s.handle_suggestion_key(&key);
        if !matches!(res, SuggestionKeyOutcome::Ignored) { cx.notify(); }
        res
    });
    match outcome {
        SuggestionKeyOutcome::Ignored => {}
        SuggestionKeyOutcome::Moved | SuggestionKeyOutcome::Dismissed => cx.stop_propagation(),
        SuggestionKeyOutcome::Advanced => {
            let d = state.read(cx).draft.clone();
            input.update(cx, |i, cx| i.set_value(d, window, cx));
            cx.stop_propagation();
        }
        SuggestionKeyOutcome::Committed => {
            input.update(cx, |i, cx| i.set_value("", window, cx));
            let snap = state.read(cx).clone();
            if let Some(cb) = on_submit { cb(&snap, window, cx); }
            cx.stop_propagation();
        }
        SuggestionKeyOutcome::Submit => {
            submit_filtered_search(state, input, on_submit, window, cx);
            cx.stop_propagation();
        }
    }
}

fn submit_filtered_search(
    state: &Entity<GlFilteredSearchState>, input: &Entity<InputState>,
    on_submit: Option<&SubmitCb>, window: &mut Window, cx: &mut App,
) {
    let cur_input = input.read(cx).value().to_string();
    let (parsed_ok, snap) = state.update(cx, |s, cx| {
        s.draft = cur_input;
        let raw = s.serialize_query();
        let ok = s.parse_query(&raw).is_ok();
        s.suggestions_open = false;
        cx.notify();
        (ok, s.clone())
    });
    if parsed_ok { input.update(cx, |i, cx| i.set_value("", window, cx)); }
    if let Some(cb) = on_submit { cb(&snap, window, cx); }
}
