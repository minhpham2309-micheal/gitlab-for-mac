//! Pajamas `GlSearchBoxByType` (debounced live search + scoped `Esc` clear) & `GlSearchBoxByClick`.

use std::rc::Rc;

use gpui_kit::{
    component::{input::{Input, InputState}, Sizable as _},
    div, px, AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement as _,
    KeyDownEvent, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window,
};

use crate::gpui_app::pajamas::components::{
    GlButton, GlButtonSize, GlButtonVariant, GlClearIconButton,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type QueryCb = Rc<dyn Fn(&str, &mut Window, &mut App)>;
type ClearHistoryCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Pajamas live search input (`Esc` clears non-empty query with `stop_propagation()`; bubbles when empty).
pub struct GlSearchBoxByType {
    id: ElementId,
    input: Entity<InputState>,
    loading: bool,
    debounce_ms: u64,
    disabled: bool,
    on_clear: Option<QueryCb>,
}

impl GlSearchBoxByType {
    pub fn new(id: impl Into<ElementId>, input: Entity<InputState>) -> Self {
        Self { id: id.into(), input, loading: false, debounce_ms: 250, disabled: false, on_clear: None }
    }
    pub fn loading(mut self, loading: bool) -> Self { self.loading = loading; self }
    pub fn debounce_ms(mut self, ms: u64) -> Self { self.debounce_ms = ms; self }
    pub fn debounce_duration_ms(&self) -> u64 { self.debounce_ms }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn on_clear(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let has_value = !self.input.read(cx).value().is_empty();
        let (inp_esc, cb_esc) = (self.input.clone(), self.on_clear.clone());
        let (inp_clr, cb_clr) = (self.input.clone(), self.on_clear);

        let mut row = div()
            .id(self.id.clone()).flex().items_center().gap(px(SpacingScale::S2)).w_full()
            .px(px(SpacingScale::S3)).py(px(SpacingScale::S1)).rounded(BorderRadius::Md.px())
            .border_1().border_color(t.control_border.hsla())
            .bg(if self.disabled { t.bg_disabled.hsla() } else { t.bg_default.hsla() })
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key.eq_ignore_ascii_case("escape") && !inp_esc.read(cx).value().is_empty() {
                    inp_esc.update(cx, |st, cx| st.set_value("", w, cx));
                    if let Some(cb) = &cb_esc { cb("", w, cx); }
                    cx.stop_propagation();
                }
            })
            .child(GlIcon::new("search").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
            .child(div().flex_1().min_w_0().child(Input::new(&self.input).appearance(false).small().disabled(self.disabled)));

        if self.loading {
            row = row.child(GlLoadingIcon::new(ElementId::NamedChild(self.id.into(), "spin".into())).size(GlLoadingSize::Sm).render(cx));
        } else if has_value && !self.disabled {
            row = row.child(
                GlClearIconButton::new(ElementId::NamedChild(self.id.into(), "clr".into()))
                    .on_click(move |_, w, cx| {
                        inp_clr.update(cx, |st, cx| st.set_value("", w, cx));
                        if let Some(cb) = &cb_clr { cb("", w, cx); }
                    })
                    .render(cx),
            );
        }
        row.into_any_element()
    }
}

/// Pajamas submit-on-click search input with optional recent searches history dropdown.
pub struct GlSearchBoxByClick {
    id: ElementId,
    input: Entity<InputState>,
    history: Vec<SharedString>,
    disabled: bool,
    on_submit: Option<QueryCb>,
    on_clear_history: Option<ClearHistoryCb>,
}

impl GlSearchBoxByClick {
    pub fn new(id: impl Into<ElementId>, input: Entity<InputState>) -> Self {
        Self { id: id.into(), input, history: Vec::new(), disabled: false, on_submit: None, on_clear_history: None }
    }
    pub fn history(mut self, items: Vec<SharedString>) -> Self { self.history = items; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn on_submit(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f)); self
    }
    pub fn on_clear_history(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear_history = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let hist_id = ElementId::NamedChild(self.id.clone().into(), "hist-open".into());
        let hist_state = window.use_keyed_state(hist_id, cx, |_, _| false);
        let hist_open = *hist_state.read(cx);
        let has_value = !self.input.read(cx).value().is_empty();

        let mut bar = div()
            .id(self.id.clone()).relative().flex().items_center().w_full()
            .rounded(BorderRadius::Md.px()).border_1().border_color(t.control_border.hsla())
            .bg(if self.disabled { t.bg_disabled.hsla() } else { t.bg_default.hsla() });

        if !self.history.is_empty() {
            let st_t = hist_state.clone();
            bar = bar.child(
                div().id(ElementId::NamedChild(self.id.clone().into(), "hist-btn".into()))
                    .px(px(SpacingScale::S2)).py(px(SpacingScale::S2)).cursor_pointer()
                    .border_r_1().border_color(t.border_subtle.hsla()).hover(move |s| s.bg(t.bg_subtle.hsla()))
                    .child(GlIcon::new("history").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
                    .on_click(move |_, _, cx| st_t.update(cx, |o, cx| { *o = !*o; cx.notify(); })),
            );
        }

        let (inp_k, cb_k) = (self.input.clone(), self.on_submit.clone());
        bar = bar.child(
            div().flex_1().min_w_0().px(px(SpacingScale::S2))
                .on_key_down(move |ev: &KeyDownEvent, w, cx| {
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
                .child(Input::new(&self.input).appearance(false).small().disabled(self.disabled)),
        );

        if has_value && !self.disabled {
            let (inp_clr, cb_clr) = (self.input.clone(), self.on_submit.clone());
            bar = bar.child(
                GlClearIconButton::new(ElementId::NamedChild(self.id.clone().into(), "clr".into()))
                    .on_click(move |_, w, cx| {
                        inp_clr.update(cx, |st, cx| st.set_value("", w, cx));
                        if let Some(cb) = &cb_clr { cb("", w, cx); }
                    })
                    .render(cx),
            );
        }

        let (inp_sub, cb_sub) = (self.input.clone(), self.on_submit.clone());
        bar = bar.child(
            GlButton::new(ElementId::NamedChild(self.id.clone().into(), "submit".into()))
                .icon("search").variant(GlButtonVariant::Default).size(GlButtonSize::Small)
                .disabled(self.disabled)
                .on_click(move |_, w, cx| {
                    let q = inp_sub.read(cx).value().to_string();
                    if let Some(cb) = &cb_sub { cb(&q, w, cx); }
                })
                .render(cx),
        );

        if hist_open && !self.history.is_empty() {
            let mut pop = div()
                .absolute().top_full().left_0().mt(px(4.0)).min_w(px(220.0)).py(px(SpacingScale::S2))
                .rounded(BorderRadius::Lg.px()).bg(t.bg_overlap.hsla()).border_1().border_color(t.border_default.hsla())
                .shadow(ShadowLevel::Md.box_shadows(dark)).flex().flex_col()
                .child(div().px(px(SpacingScale::S3)).py(px(SpacingScale::S1)).text_size(TypeScale::S100.px())
                    .font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_subtle.hsla()).child("Recent searches"));
            for (ix, item) in self.history.iter().enumerate() {
                let (txt, inp_p, cb_p, st_c) = (item.clone(), self.input.clone(), self.on_submit.clone(), hist_state.clone());
                pop = pop.child(
                    div().id(ElementId::NamedChild(self.id.clone().into(), format!("h-{ix}").into()))
                        .px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).cursor_pointer()
                        .text_size(TypeScale::S200.px()).text_color(t.text_default.hsla())
                        .hover(move |s| s.bg(t.bg_subtle.hsla())).child(txt.clone())
                        .on_click(move |_, w, cx| {
                            inp_p.update(cx, |s, cx| s.set_value(txt.clone(), w, cx));
                            st_c.update(cx, |o, cx| { *o = false; cx.notify(); });
                            if let Some(cb) = &cb_p { cb(&txt, w, cx); }
                        }),
                );
            }
            if let Some(clr_h) = self.on_clear_history {
                pop = pop.child(div().px(px(SpacingScale::S3)).pt(px(SpacingScale::S1)).border_t_1().border_color(t.border_subtle.hsla()).child(
                    GlButton::new(ElementId::NamedChild(self.id.into(), "clr-hist".into()))
                        .label("Clear recent searches").variant(GlButtonVariant::Link).size(GlButtonSize::Small)
                        .on_click(move |_, w, cx| { hist_state.update(cx, |o, cx| { *o = false; cx.notify(); }); clr_h(w, cx); })
                        .render(cx),
                ));
            }
            bar = bar.child(pop);
        }
        bar.into_any_element()
    }
}
