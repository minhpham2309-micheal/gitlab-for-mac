//! Pajamas `GlFilteredSearch` bar, `GlFilteredSearchToken`, `GlFilteredSearchTokenSegment`, and `GlFilteredSearchTerm`.

use std::rc::Rc;

use gpui_kit::{
    component::{input::{Input, InputState}, Sizable as _},
    deferred, div, px, AnyElement, App, ClickEvent, ElementId, Entity, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, MouseButton, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::components::{GlClearIconButton, GlCloseButton};
use crate::gpui_app::pajamas::foundations::{BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _};

use super::filtered_search_model::{GlFilteredSearchState, GlFilteredSearchTokenData};
use super::filtered_search_suggestions::GlFilteredSearchSuggestionList;

type SubmitCb = Rc<dyn Fn(&GlFilteredSearchState, &mut Window, &mut App)>;
type RemoveCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Single segment inside [`GlFilteredSearchToken`] (`key`, `operator`, or `value`).
pub struct GlFilteredSearchTokenSegment { text: SharedString, token_key: &'static str }

impl GlFilteredSearchTokenSegment {
    pub fn new(text: impl Into<SharedString>, emphasized: bool) -> Self {
        let token_key = if emphasized {
            "filtered-search.token.operator.background.color.default"
        } else {
            "filtered-search.token.type.background.color.default"
        };
        Self { text: text.into(), token_key }
    }
    fn data(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), token_key: "filtered-search.token.data.background.color.default" }
    }
    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let bg = token_color(self.token_key, dark).unwrap_or(t.bg_subtle.hsla());
        div().h(px(22.0)).px(px(6.0)).flex().items_center().bg(bg).text_size(TypeScale::S100.px())
            .text_color(t.text_default.hsla()).child(self.text).into_any_element()
    }
}

/// Three-segment filter token (`key | operator | value` + dismiss button).
pub struct GlFilteredSearchToken {
    id: ElementId,
    data: GlFilteredSearchTokenData,
    on_remove: Option<RemoveCb>,
}

impl GlFilteredSearchToken {
    pub fn new(id: impl Into<ElementId>, data: GlFilteredSearchTokenData) -> Self {
        Self { id: id.into(), data, on_remove: None }
    }
    pub fn on_remove(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f)); self
    }
    pub fn render(self, cx: &App) -> AnyElement {
        let mut pill = div()
            .id(self.id.clone()).h(px(22.0)).flex().items_center().overflow_hidden()
            .rounded(BorderRadius::Sm.px())
            .child(GlFilteredSearchTokenSegment::new(self.data.key, false).render(cx))
            .child(GlFilteredSearchTokenSegment::new(self.data.operator.symbol(), true).render(cx))
            .child(GlFilteredSearchTokenSegment::data(self.data.value).render(cx));
        if let Some(cb) = self.on_remove {
            let cid = ElementId::NamedChild(self.id.into(), "rm".into());
            pill = pill.child(GlCloseButton::new(cid).on_click(move |e, w, cx| cb(e, w, cx)).render(cx));
        }
        pill.into_any_element()
    }
}

/// Free-text search term pill inside [`GlFilteredSearch`].
pub struct GlFilteredSearchTerm { pub text: SharedString }

impl GlFilteredSearchTerm {
    pub fn new(text: impl Into<SharedString>) -> Self { Self { text: text.into() } }
    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        div().px(px(SpacingScale::S2)).py(px(1.0)).rounded(BorderRadius::Md.px()).bg(t.bg_subtle.hsla())
            .text_size(TypeScale::S200.px()).text_color(t.text_default.hsla()).child(self.text).into_any_element()
    }
}

/// Pajamas tokenized filtered search query bar with suggestion menu and keyboard editing.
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

    pub fn render(self, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let draft_val = self.input.read(cx).value().to_string();
        if self.state.read(cx).draft != draft_val {
            self.state.update(cx, |s, _| {
                s.draft = draft_val;
                s.suggestions_open = !s.active_suggestions().is_empty();
            });
        }
        let snap = self.state.read(cx).clone();
        let has_content = !snap.tokens.is_empty() || !snap.terms.is_empty() || !snap.draft.is_empty();

        let (st_keys, inp_keys, cb_keys) = (self.state.clone(), self.input.clone(), self.on_submit.clone());
        let st_open = self.state.clone();
        let mut tokens_row = div()
            .flex_1().min_w_0().flex().items_center().flex_wrap().gap(px(SpacingScale::S2))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                st_open.update(cx, |s, cx| {
                    if !s.suggestions_open && !s.active_suggestions().is_empty() {
                        s.suggestions_open = true;
                        cx.notify();
                    }
                });
            })
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                let key = ev.keystroke.key.to_ascii_lowercase();
                if key == "escape" && st_keys.read(cx).suggestions_open {
                    st_keys.update(cx, |s, cx| { s.suggestions_open = false; cx.notify(); });
                    cx.stop_propagation();
                } else if key == "backspace" && inp_keys.read(cx).value().is_empty() {
                    if st_keys.update(cx, |s, cx| { let ok = s.backspace_on_empty_draft(); cx.notify(); ok }) {
                        let d = st_keys.read(cx).draft.clone();
                        inp_keys.update(cx, |i, cx| i.set_value(d, w, cx));
                        cx.stop_propagation();
                    }
                } else if key == "enter" {
                    submit_filtered_search(&st_keys, &inp_keys, cb_keys.as_ref(), w, cx);
                    cx.stop_propagation();
                }
            });

        for (ix, tok) in snap.tokens.iter().enumerate() {
            let (st_rm, cb_rm) = (self.state.clone(), self.on_submit.clone());
            let tid = ElementId::NamedChild(self.id.clone().into(), format!("tok-{ix}").into());
            tokens_row = tokens_row.child(
                GlFilteredSearchToken::new(tid, tok.clone())
                    .on_remove(move |_, w, cx| {
                        let s = st_rm.update(cx, |s, cx| { s.remove_token(ix); cx.notify(); s.clone() });
                        if let Some(cb) = &cb_rm { cb(&s, w, cx); }
                    })
                    .render(cx),
            );
        }
        for term in &snap.terms { tokens_row = tokens_row.child(GlFilteredSearchTerm::new(term.clone()).render(cx)); }
        tokens_row = tokens_row.child(div().flex_1().min_w(px(120.0)).child(Input::new(&self.input).appearance(false).small()));

        let mut bar = div()
            .id(self.id.clone()).relative().w_full().min_h(px(32.0)).flex().items_center()
            .rounded(BorderRadius::Md.px()).border_1().border_color(t.control_border.hsla())
            .bg(t.bg_default.hsla())
            .child(
                div().flex_1().min_w_0().pl(px(SpacingScale::S3)).pr(px(SpacingScale::S2)).py(px(2.0))
                    .flex().items_center().gap(px(SpacingScale::S2))
                    .child(GlIcon::new("filter").size(GlIconSize::Px14).color(t.icon_subtle.hsla()).build(cx))
                    .child(tokens_row),
            );

        if has_content {
            let (st_clr, inp_clr, cb_clr) = (self.state.clone(), self.input.clone(), self.on_submit.clone());
            bar = bar.child(
                div().pr(px(SpacingScale::S1)).child(
                    GlClearIconButton::new(ElementId::NamedChild(self.id.clone().into(), "clr-all".into()))
                        .on_click(move |_, w, cx| {
                            let s = st_clr.update(cx, |s, cx| { s.clear(); cx.notify(); s.clone() });
                            inp_clr.update(cx, |i, cx| i.set_value("", w, cx));
                            if let Some(cb) = &cb_clr { cb(&s, w, cx); }
                        }).render(cx),
                ),
            );
        }

        let (st_sub, inp_sub, cb_sub) = (self.state.clone(), self.input.clone(), self.on_submit.clone());
        bar = bar.child(
            div().id(ElementId::NamedChild(self.id.clone().into(), "go".into()))
                .w(px(32.0)).h(px(30.0)).flex_shrink_0().rounded_r(BorderRadius::Md.px())
                .border_l_1().border_color(t.border_default.hsla())
                .flex().items_center().justify_center().cursor_pointer()
                .hover(move |s| s.bg(t.bg_subtle.hsla()))
                .on_click(move |_, w, cx| submit_filtered_search(&st_sub, &inp_sub, cb_sub.as_ref(), w, cx))
                .child(GlIcon::new("search").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
                .test_support(),
        );

        if snap.suggestions_open {
            let (st_pick, inp_pick, cb_pick, st_dis) =
                (self.state.clone(), self.input, self.on_submit, self.state);
            let list = GlFilteredSearchSuggestionList::new(
                ElementId::NamedChild(self.id.into(), "sugg".into()), snap.active_suggestions(),
            )
            .header("Filters").highlighted(snap.highlighted_suggestion)
            .on_pick(move |sg, w, cx| {
                let (committed, next_draft, snap_after) = st_pick.update(cx, |s, cx| {
                    let committed = s.apply_suggestion(sg.value.as_ref());
                    cx.notify();
                    (committed, s.draft.clone(), s.clone())
                });
                inp_pick.update(cx, |i, cx| i.set_value(next_draft, w, cx));
                if committed && let Some(cb) = &cb_pick { cb(&snap_after, w, cx); }
            })
            .on_dismiss(move |_, cx| st_dis.update(cx, |s, cx| { s.suggestions_open = false; cx.notify(); }))
            .render(cx);
            bar = bar.child(deferred(div().absolute().top_full().left_0().mt(px(4.0)).child(list)).with_priority(25));
        }
        bar.into_any_element()
    }
}

fn submit_filtered_search(
    state: &Entity<GlFilteredSearchState>,
    input: &Entity<InputState>,
    on_submit: Option<&SubmitCb>,
    window: &mut Window,
    cx: &mut App,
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
    if parsed_ok {
        input.update(cx, |i, cx| i.set_value("", window, cx));
    }
    if let Some(cb) = on_submit { cb(&snap, window, cx); }
}
