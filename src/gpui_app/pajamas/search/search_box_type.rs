//! Pajamas `GlSearchBoxByType`: `32px`/`8px` live search with executed `debounce_ms`,
//! side-by-side spinner + clear button, refocus-on-clear, and focus-scoped `Esc`.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    component::{input::{Input, InputState}, FocusableExt as _, Sizable as _},
    div, px, AnyElement, App, ElementId, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, RenderOnce, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::GlClearIconButton;
use crate::gpui_app::pajamas::forms::{apply_control_frame, ControlFrameOpts, FormControlColors};
use crate::gpui_app::pajamas::foundations::{GlIcon, GlIconSize, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type QueryCb = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(Clone, Default)]
struct DebounceTracker {
    last_value: String,
    generation: u64,
    disabled: bool,
}

/// Pajamas live search input (`Esc` clears non-empty query with `stop_propagation()`; bubbles when empty).
#[derive(IntoElement)]
pub struct GlSearchBoxByType {
    id: ElementId,
    input: Entity<InputState>,
    loading: bool,
    debounce_ms: u64,
    disabled: bool,
    on_change: Option<QueryCb>,
    on_clear: Option<QueryCb>,
}

impl GlSearchBoxByType {
    pub fn new(id: impl Into<ElementId>, input: Entity<InputState>) -> Self {
        Self { id: id.into(), input, loading: false, debounce_ms: 250, disabled: false, on_change: None, on_clear: None }
    }
    pub fn loading(mut self, loading: bool) -> Self { self.loading = loading; self }
    pub fn debounce_ms(mut self, ms: u64) -> Self { self.debounce_ms = ms; self }
    pub fn debounce_duration_ms(&self) -> u64 { self.debounce_ms }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn on_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self { self.on_change = Some(Rc::new(f)); self }
    pub fn on_clear(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self { self.on_clear = Some(Rc::new(f)); self }
    pub fn render(self, _cx: &App) -> AnyElement { self.into_any_element() }
}

impl RenderOnce for GlSearchBoxByType {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let c = FormControlColors::resolve(dark);
        let cur_val = self.input.read(cx).value().to_string();
        let has_value = !cur_val.is_empty();
        let focused = !self.disabled && self.input.read(cx).focus_handle(cx).is_focused(window);

        let deb_id = ElementId::NamedChild(self.id.clone().into(), "deb".into());
        let (init_val, init_dis) = (cur_val.clone(), self.disabled);
        let deb_st = window.use_keyed_state(deb_id, cx, |_, _| DebounceTracker {
            last_value: init_val, generation: 0, disabled: init_dis,
        });

        if self.disabled {
            if !deb_st.read(cx).disabled || deb_st.read(cx).last_value != cur_val {
                deb_st.update(cx, |s, _| {
                    s.disabled = true;
                    s.last_value = cur_val.clone();
                    s.generation = s.generation.wrapping_add(1);
                });
            }
        } else if deb_st.read(cx).disabled {
            deb_st.update(cx, |s, _| { s.disabled = false; s.last_value = cur_val.clone(); });
        } else if let Some(cb) = self.on_change.clone() && deb_st.read(cx).last_value != cur_val {
            let seq = deb_st.update(cx, |s, _| {
                s.last_value = cur_val.clone();
                s.generation = s.generation.wrapping_add(1);
                s.generation
            });
            let (delay_ms, st_chk, inp_chk, q_emit) = (self.debounce_ms, deb_st.clone(), self.input.clone(), cur_val);
            window.spawn(cx, async move |cx| {
                if delay_ms > 0 {
                    cx.background_executor().timer(Duration::from_millis(delay_ms)).await;
                }
                let _ = cx.update(|w, cx| {
                    let st = st_chk.read(cx);
                    if !st.disabled && st.generation == seq && inp_chk.read(cx).value().as_ref() == q_emit {
                        cb(&q_emit, w, cx);
                    }
                });
            }).detach();
        }

        let (inp_esc, cb_esc, deb_esc, dis_esc) = (self.input.clone(), self.on_clear.clone(), deb_st.clone(), self.disabled);
        let (inp_clr, cb_clr, deb_clr) = (self.input.clone(), self.on_clear, deb_st);
        let mut row = apply_control_frame(
            div().id(self.id.clone()).w_full().h(px(32.0)).flex().items_center()
                .gap(px(SpacingScale::S2)).px(px(SpacingScale::S4)).text_size(TypeScale::S300.px()),
            c, ControlFrameOpts { dark, disabled: self.disabled, focused, ..Default::default() },
        )
        .on_key_down(move |ev: &KeyDownEvent, w, cx| {
            let m = &ev.keystroke.modifiers;
            if dis_esc || m.platform || m.control || m.alt { return; }
            if ev.keystroke.key.eq_ignore_ascii_case("escape") && !inp_esc.read(cx).value().is_empty() {
                deb_esc.update(cx, |s, _| { s.last_value.clear(); s.generation = s.generation.wrapping_add(1); });
                inp_esc.update(cx, |st, cx| st.set_value("", w, cx));
                if let Some(cb) = &cb_esc { cb("", w, cx); }
                cx.stop_propagation();
            }
        })
        .child(GlIcon::new("search").size(GlIconSize::Px16).color(if self.disabled { t.icon_disabled.hsla() } else { t.icon_subtle.hsla() }).build(cx))
        .child(div().flex_1().min_w_0().child(
            Input::new(&self.input).appearance(false).bordered(false).focus_ring(false).px_0().small().disabled(self.disabled),
        ));

        if self.loading {
            row = row.child(
                GlLoadingIcon::new(ElementId::NamedChild(self.id.clone().into(), "spin".into()))
                    .size(GlLoadingSize::Sm).render(cx),
            );
        }
        if has_value && !self.disabled {
            row = row.child(
                GlClearIconButton::new(ElementId::NamedChild(self.id.into(), "clr".into()))
                    .on_click(move |_, w, cx| {
                        deb_clr.update(cx, |s, _| { s.last_value.clear(); s.generation = s.generation.wrapping_add(1); });
                        inp_clr.update(cx, |st, cx| st.set_value("", w, cx));
                        let fh = inp_clr.read(cx).focus_handle(cx);
                        w.focus(&fh, cx);
                        if let Some(cb) = &cb_clr { cb("", w, cx); }
                    }).render(cx),
            );
        }
        row
    }
}
