//! Pajamas `GlFormCheckbox`, `GlFormCheckboxGroup`, `GlFormRadio`, and `GlFormRadioGroup`.

use std::rc::Rc;

use gpui_kit::{
    base::RadioGroup as BaseRadioGroup,
    component::{checkbox::Checkbox, radio::Radio, Disableable as _},
    div, px, AnyElement, App, Axis, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type BoolCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type ToggleValueCb = Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)>;
type RadioIndexCb = Rc<dyn Fn(usize, &mut Window, &mut App)>;

fn wrap_with_help(ctrl: impl IntoElement, help: Option<SharedString>, disabled: bool, cx: &App) -> AnyElement {
    let mut col = div().flex().flex_col().gap(px(SpacingScale::S2)).child(ctrl);
    if let Some(text) = help {
        let t = cx.pajamas();
        col = col.child(div().pl(px(24.0)).text_size(TypeScale::S300.px())
            .text_color(if disabled { t.text_disabled.hsla() } else { t.text_subtle.hsla() }).child(text));
    }
    col.into_any_element()
}

fn legend_heading(text: SharedString, cx: &App) -> gpui_kit::Div {
    div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight()).text_color(cx.pajamas().text_heading.hsla()).child(text)
}

/// Pajamas checkbox wrapping `gpui_kit::component::checkbox::Checkbox` with indeterminate & help text.
pub struct GlFormCheckbox {
    id: ElementId,
    label: SharedString,
    help: Option<SharedString>,
    checked: bool,
    indeterminate: bool,
    disabled: bool,
    on_change: Option<BoolCb>,
}

impl GlFormCheckbox {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self { id: id.into(), label: label.into(), help: None, checked: false, indeterminate: false, disabled: false, on_change: None }
    }
    pub fn help(mut self, text: impl Into<SharedString>) -> Self { self.help = Some(text.into()); self }
    pub fn checked(mut self, checked: bool) -> Self { self.checked = checked; self }
    pub fn indeterminate(mut self, ind: bool) -> Self { self.indeterminate = ind; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let mut cb = Checkbox::new(self.id).label(self.label).checked(self.checked)
            .indeterminate(self.indeterminate).disabled(self.disabled).text_size(TypeScale::S300.px());
        if let Some(f) = self.on_change { cb = cb.on_change(move |v, w, cx| f(*v, w, cx)); }
        wrap_with_help(cb, self.help, self.disabled, cx)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlFormCheckboxOption {
    pub value: SharedString,
    pub label: SharedString,
    pub help: Option<SharedString>,
    pub disabled: bool,
}

impl GlFormCheckboxOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { value: value.into(), label: label.into(), help: None, disabled: false }
    }
    pub fn help(mut self, h: impl Into<SharedString>) -> Self { self.help = Some(h.into()); self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
}

/// Pajamas checkbox group (vertically stacked with `8px` gaps per Pajamas guidelines).
pub struct GlFormCheckboxGroup {
    id: ElementId,
    legend: Option<SharedString>,
    options: Vec<GlFormCheckboxOption>,
    selected: Vec<SharedString>,
    on_toggle: Option<ToggleValueCb>,
}

impl GlFormCheckboxGroup {
    pub fn new(id: impl Into<ElementId>, options: Vec<GlFormCheckboxOption>, selected: Vec<SharedString>) -> Self {
        Self { id: id.into(), legend: None, options, selected, on_toggle: None }
    }
    pub fn legend(mut self, l: impl Into<SharedString>) -> Self { self.legend = Some(l.into()); self }
    /// Preserved for API compatibility; Pajamas enforces vertical stacking for checkbox groups.
    pub fn inline(self, _inline: bool) -> Self { self }
    pub fn on_toggle(mut self, f: impl Fn(&SharedString, bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let mut wrap = div().id(self.id.clone()).flex().flex_col().gap(px(SpacingScale::S3));
        if let Some(legend) = self.legend { wrap = wrap.child(legend_heading(legend, cx)); }
        let mut list = div().flex().flex_col().gap(px(SpacingScale::S3));
        for (ix, opt) in self.options.into_iter().enumerate() {
            let checked = self.selected.iter().any(|v| v == &opt.value);
            let mut item = GlFormCheckbox::new(
                ElementId::NamedChild(self.id.clone().into(), format!("cb-{ix}").into()), opt.label,
            ).checked(checked).disabled(opt.disabled);
            if let Some(h) = opt.help { item = item.help(h); }
            if let Some(cb) = self.on_toggle.clone() {
                let val = opt.value;
                item = item.on_change(move |next, w, cx| cb(&val, next, w, cx));
            }
            list = list.child(item.render(cx));
        }
        wrap.child(list).into_any_element()
    }
}

/// Pajamas single radio button wrapping `gpui_kit::component::radio::Radio`.
pub struct GlFormRadio {
    id: ElementId,
    label: SharedString,
    help: Option<SharedString>,
    checked: bool,
    disabled: bool,
    on_change: Option<BoolCb>,
}

impl GlFormRadio {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self { id: id.into(), label: label.into(), help: None, checked: false, disabled: false, on_change: None }
    }
    pub fn help(mut self, h: impl Into<SharedString>) -> Self { self.help = Some(h.into()); self }
    pub fn checked(mut self, c: bool) -> Self { self.checked = c; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let mut r = Radio::new(self.id).label(self.label).checked(self.checked)
            .disabled(self.disabled).text_size(TypeScale::S300.px());
        if let Some(f) = self.on_change { r = r.on_change(move |v, w, cx| f(*v, w, cx)); }
        wrap_with_help(r, self.help, self.disabled, cx)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlFormRadioOption {
    pub label: SharedString,
    pub help: Option<SharedString>,
    pub disabled: bool,
}

impl GlFormRadioOption {
    pub fn new(label: impl Into<SharedString>) -> Self { Self { label: label.into(), help: None, disabled: false } }
    pub fn help(mut self, h: impl Into<SharedString>) -> Self { self.help = Some(h.into()); self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
}

/// Pajamas radio button group (vertically stacked with `8px` gaps and per-option help text).
pub struct GlFormRadioGroup {
    id: ElementId,
    legend: Option<SharedString>,
    options: Vec<GlFormRadioOption>,
    selected_index: Option<usize>,
    disabled: bool,
    on_change: Option<RadioIndexCb>,
}

impl GlFormRadioGroup {
    pub fn new(id: impl Into<ElementId>, options: Vec<GlFormRadioOption>, selected_index: Option<usize>) -> Self {
        Self { id: id.into(), legend: None, options, selected_index, disabled: false, on_change: None }
    }
    pub fn legend(mut self, l: impl Into<SharedString>) -> Self { self.legend = Some(l.into()); self }
    /// Preserved for API compatibility; Pajamas enforces vertical stacking for radio groups.
    pub fn horizontal(self) -> Self { self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn on_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let mut list = div().flex().flex_col().gap(px(SpacingScale::S3));
        for (ix, opt) in self.options.into_iter().enumerate() {
            let mut item = GlFormRadio::new(
                ElementId::NamedChild(self.id.clone().into(), format!("r-{ix}").into()), opt.label,
            ).checked(self.selected_index == Some(ix)).disabled(self.disabled || opt.disabled);
            if let Some(h) = opt.help { item = item.help(h); }
            if let Some(cb) = self.on_change.clone() { item = item.on_change(move |_, w, cx| cb(ix, w, cx)); }
            list = list.child(item.render(cx));
        }
        let rg = BaseRadioGroup::new(ElementId::NamedChild(self.id.clone().into(), "rg".into()))
            .axis(Axis::Vertical).child(list);
        let mut wrap = div().id(self.id).flex().flex_col().gap(px(SpacingScale::S3));
        if let Some(l) = self.legend { wrap = wrap.child(legend_heading(l, cx)); }
        wrap.child(rg).into_any_element()
    }
}
