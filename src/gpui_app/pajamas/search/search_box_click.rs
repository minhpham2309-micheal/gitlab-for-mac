//! Pajamas `GlSearchBoxByClick`: `32px`/`8px` submit-on-click search with flush tertiary
//! submit slot, refocus-on-clear, and disabled-safe scrollable `Positioner` recent-searches popup.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    base::{Placement, Positioner},
    component::{input::{Input, InputState}, FocusableExt as _, Sizable as _},
    deferred, div, px, AnyElement, App, Bounds, ElementId, Entity, Focusable as _,
    InteractiveElement as _, IntoElement as _, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::a11y::FocusReturnHandle;
use crate::gpui_app::pajamas::components::{GlButton, GlButtonSize, GlButtonVariant, GlClearIconButton};
use crate::gpui_app::pajamas::dropdowns::GlDropdownColors;
use crate::gpui_app::pajamas::forms::{
    apply_control_frame, ControlFrameOpts, FormControlColors, ValidationState,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type QueryCb = Rc<dyn Fn(&str, &mut Window, &mut App)>;
type ClearHistoryCb = Rc<dyn Fn(&mut Window, &mut App)>;

fn close_history(ret: &Entity<FocusReturnHandle>, hist_state: &Entity<bool>, w: &mut Window, cx: &mut App) {
    ret.read(cx).clone().restore(w, cx);
    hist_state.update(cx, |o, cx| { *o = false; cx.notify(); });
}

/// Pajamas submit-on-click search input with optional recent searches history dropdown.
pub struct GlSearchBoxByClick {
    id: ElementId,
    input: Entity<InputState>,
    history: Vec<SharedString>,
    show_history: bool,
    disabled: bool,
    on_submit: Option<QueryCb>,
    on_clear_history: Option<ClearHistoryCb>,
}

impl GlSearchBoxByClick {
    pub fn new(id: impl Into<ElementId>, input: Entity<InputState>) -> Self {
        Self { id: id.into(), input, history: Vec::new(), show_history: false, disabled: false, on_submit: None, on_clear_history: None }
    }
    pub fn history(mut self, items: Vec<SharedString>) -> Self { self.history = items; self }
    pub fn show_history(mut self, show: bool) -> Self { self.show_history = show; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn on_submit(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self { self.on_submit = Some(Rc::new(f)); self }
    pub fn on_clear_history(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self { self.on_clear_history = Some(Rc::new(f)); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let (c, dd) = (FormControlColors::resolve(dark), GlDropdownColors::resolve(dark));
        let child_id = |name: &str| ElementId::NamedChild(self.id.clone().into(), SharedString::from(name.to_string()));
        let hist_state = window.use_keyed_state(child_id("hist-open"), cx, |_, _| false);
        let bounds_st = window.use_keyed_state(child_id("hist-bounds"), cx, |_, _| Rc::new(Cell::new(Bounds::<Pixels>::default())));
        let panel_fh = window.use_keyed_state(child_id("hist-pfh"), cx, |_, cx| cx.focus_handle()).read(cx).clone();
        let ret_st = window.use_keyed_state(child_id("hist-ret"), cx, |_, _| FocusReturnHandle::default());
        let bounds_cell = bounds_st.read(cx).clone();
        let hist_open = *hist_state.read(cx) && !self.disabled;
        let has_value = !self.input.read(cx).value().is_empty();
        let focused = !self.disabled && self.input.read(cx).focus_handle(cx).is_focused(window);
        let show_hist_btn = self.show_history || !self.history.is_empty();

        let border = c.border_for_state(ValidationState::Neutral, self.disabled, focused);
        let mut bar = apply_control_frame(
            div().id(self.id.clone()).relative().w_full().h(px(32.0)).flex().items_center().text_size(TypeScale::S300.px()),
            c, ControlFrameOpts { dark, disabled: self.disabled, focused, ..Default::default() },
        );

        if show_hist_btn {
            let b_track = bounds_cell.clone();
            let mut hbtn = div()
                .id(child_id("hist-btn")).h_full().px(px(SpacingScale::S3)).flex().items_center().justify_center()
                .rounded_l(BorderRadius::Lg.px()).border_r_1().border_color(border)
                .child(GlIcon::new("history").size(GlIconSize::Px16)
                    .color(if self.disabled { t.icon_disabled.hsla() } else { t.icon_subtle.hsla() }).build(cx));
            if !self.disabled {
                let (st_t, p_f, r_s) = (hist_state.clone(), panel_fh.clone(), ret_st.clone());
                hbtn = hbtn.cursor_pointer().hover(move |s| s.bg(t.bg_subtle.hsla())).on_click(move |_, w, cx| {
                    if *st_t.read(cx) {
                        close_history(&r_s, &st_t, w, cx);
                    } else {
                        let ret = FocusReturnHandle::capture(w, cx);
                        r_s.update(cx, |r, _| *r = ret);
                        w.focus(&p_f, cx);
                        st_t.update(cx, |o, cx| { *o = true; cx.notify(); });
                    }
                });
            }
            bar = bar.child(div().h_full().on_children_prepainted(move |bs, _, _| {
                if let Some(b) = bs.first() { b_track.set(*b); }
            }).child(hbtn));
        }

        let (inp_k, cb_k, dis_k) = (self.input.clone(), self.on_submit.clone(), self.disabled);
        bar = bar.child(
            div().flex_1().min_w_0().px(px(SpacingScale::S4))
                .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                    let m = &ev.keystroke.modifiers;
                    if dis_k || m.platform || m.control || m.alt { return; }
                    let k = ev.keystroke.key.to_ascii_lowercase();
                    if k == "enter" {
                        let q = inp_k.read(cx).value().to_string();
                        if let Some(cb) = &cb_k { cb(&q, w, cx); }
                        cx.stop_propagation();
                    } else if k == "escape" && !inp_k.read(cx).value().is_empty() {
                        inp_k.update(cx, |st, cx| st.set_value("", w, cx));
                        if let Some(cb) = &cb_k { cb("", w, cx); }
                        cx.stop_propagation();
                    }
                })
                .child(Input::new(&self.input).appearance(false).bordered(false).focus_ring(false).px_0().small().disabled(self.disabled)),
        );

        if has_value && !self.disabled {
            let (inp_clr, cb_clr) = (self.input.clone(), self.on_submit.clone());
            bar = bar.child(
                GlClearIconButton::new(child_id("clr")).on_click(move |_, w, cx| {
                    inp_clr.update(cx, |st, cx| st.set_value("", w, cx));
                    let fh = inp_clr.read(cx).focus_handle(cx);
                    w.focus(&fh, cx);
                    if let Some(cb) = &cb_clr { cb("", w, cx); }
                }).render(cx),
            );
        }

        let (inp_sub, cb_sub) = (self.input.clone(), self.on_submit.clone());
        let mut sub_btn = div()
            .id(child_id("submit")).role(Role::Button).aria_label("Search")
            .w(px(32.0)).h_full().flex_shrink_0().rounded_r(BorderRadius::Lg.px())
            .border_l_1().border_color(border).flex().items_center().justify_center()
            .child(GlIcon::new("search").size(GlIconSize::Px16)
                .color(if self.disabled { t.icon_disabled.hsla() } else { t.icon_subtle.hsla() }).build(cx));
        if !self.disabled {
            sub_btn = sub_btn.cursor_pointer().hover(move |s| s.bg(t.bg_subtle.hsla())).on_click(move |_, w, cx| {
                let q = inp_sub.read(cx).value().to_string();
                if let Some(cb) = &cb_sub { cb(&q, w, cx); }
            });
        }
        bar = bar.child(sub_btn.test_support());

        if hist_open {
            let (st_out, st_esc, b_out, r_out, r_esc, r_clr) = (
                hist_state.clone(), hist_state.clone(), bounds_cell.clone(), ret_st.clone(), ret_st.clone(), ret_st,
            );
            let mut pop = div()
                .id(child_id("hist-pop")).track_focus(&panel_fh).min_w(px(248.0)).max_w(px(360.0))
                .max_h(px(312.0)).overflow_y_scroll().py(px(SpacingScale::S2))
                .rounded(BorderRadius::Lg.px()).bg(dd.bg).shadow(ShadowLevel::Md.box_shadows(dark))
                .flex().flex_col().occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down_out(move |ev: &MouseDownEvent, w, cx| {
                    if !b_out.get().contains(&ev.position) { close_history(&r_out, &st_out, w, cx); }
                })
                .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                    if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                        close_history(&r_esc, &st_esc, w, cx);
                        cx.stop_propagation();
                    }
                })
                .child(div().px(px(SpacingScale::S4)).py(px(SpacingScale::S2)).text_size(TypeScale::S100.px())
                    .font_weight(FontWeightToken::Bold.weight()).text_color(dd.header_text).child("Recent searches"));

            if self.history.is_empty() {
                pop = pop.child(div().px(px(SpacingScale::S4)).py(px(SpacingScale::S3))
                    .text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).child("No recent searches"));
            } else {
                for (ix, item) in self.history.iter().enumerate() {
                    let (txt, inp_p, cb_p, st_c) = (item.clone(), self.input.clone(), self.on_submit.clone(), hist_state.clone());
                    pop = pop.child(
                        div().id(child_id(&format!("h-{ix}"))).mx(px(SpacingScale::S1)).px(px(SpacingScale::S4))
                            .py(px(SpacingScale::S3)).rounded(BorderRadius::Md.px()).cursor_pointer()
                            .text_size(TypeScale::S300.px()).text_color(dd.item_text)
                            .hover(move |s| s.bg(dd.item_hover_bg)).child(txt.clone())
                            .on_click(move |_, w, cx| {
                                inp_p.update(cx, |s, cx| s.set_value(txt.clone(), w, cx));
                                st_c.update(cx, |o, cx| { *o = false; cx.notify(); });
                                let fh = inp_p.read(cx).focus_handle(cx);
                                w.focus(&fh, cx);
                                if let Some(cb) = &cb_p { cb(&txt, w, cx); }
                            }),
                    );
                }
                if let Some(clr_h) = self.on_clear_history {
                    pop = pop.child(div().px(px(SpacingScale::S4)).pt(px(SpacingScale::S2)).border_t_1().border_color(dd.divider).child(
                        GlButton::new(child_id("clr-hist"))
                            .label("Clear recent searches").variant(GlButtonVariant::Link).size(GlButtonSize::Small)
                            .on_click(move |_, w, cx| { close_history(&r_clr, &hist_state, w, cx); clr_h(w, cx); })
                            .render(cx),
                    ));
                }
            }
            bar = bar.child(deferred(Positioner::side(bounds_cell.get()).placement(Placement::Bottom).offset(px(4.0)).child(pop)).with_priority(100));
        }
        bar.into_any_element()
    }
}
