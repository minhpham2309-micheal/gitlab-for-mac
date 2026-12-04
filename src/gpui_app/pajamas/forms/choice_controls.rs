//! Pajamas `GlFormCheckbox`, `GlFormCheckboxGroup`, `GlFormRadio`, and `GlFormRadioGroup`.

use std::rc::Rc;

use gpui_kit::{
    component::{checkbox::Checkbox, radio::{Radio, RadioGroup}, Disableable as _},
    div, px, AnyElement, App, Axis, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type BoolCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type ToggleValueCb = Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)>;
type RadioIndexCb = Rc<dyn Fn(usize, &mut Window, &mut App)>;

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
            .indeterminate(self.indeterminate).disabled(self.disabled);
        if let Some(f) = self.on_change { cb = cb.on_change(move |v, w, cx| f(*v, w, cx)); }
        let mut col = div().flex().flex_col().gap(px(2.0)).child(cb);
        if let Some(help) = self.help {
            col = col.child(div().pl(px(24.0)).text_size(TypeScale::S100.px()).text_color(cx.pajamas().text_subtle.hsla()).child(help));
        }
        col.into_any_element()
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

/// Pajamas vertical or inline checkbox group.
pub struct GlFormCheckboxGroup {
    id: ElementId,
    legend: Option<SharedString>,
    options: Vec<GlFormCheckboxOption>,
    selected: Vec<SharedString>,
    inline: bool,
    on_toggle: Option<ToggleValueCb>,
}

impl GlFormCheckboxGroup {
    pub fn new(id: impl Into<ElementId>, options: Vec<GlFormCheckboxOption>, selected: Vec<SharedString>) -> Self {
        Self { id: id.into(), legend: None, options, selected, inline: false, on_toggle: None }
    }
    pub fn legend(mut self, l: impl Into<SharedString>) -> Self { self.legend = Some(l.into()); self }
    pub fn inline(mut self, inline: bool) -> Self { self.inline = inline; self }
    pub fn on_toggle(mut self, f: impl Fn(&SharedString, bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let mut wrap = div().id(self.id.clone()).flex().flex_col().gap(px(SpacingScale::S2));
        if let Some(legend) = self.legend {
            wrap = wrap.child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Semibold.weight())
                .text_color(cx.pajamas().text_heading.hsla()).child(legend));
        }
        let mut list = if self.inline {
            div().flex().items_center().flex_wrap().gap(px(SpacingScale::S4))
        } else {
            div().flex().flex_col().gap(px(SpacingScale::S2))
        };
        for (ix, opt) in self.options.into_iter().enumerate() {
            let checked = self.selected.iter().any(|v| v == &opt.value);
            let mut item = GlFormCheckbox::new(ElementId::NamedChild(self.id.clone().into(), format!("cb-{ix}").into()), opt.label)
                .checked(checked).disabled(opt.disabled);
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
        let mut r = Radio::new(self.id).label(self.label).checked(self.checked).disabled(self.disabled);
        if let Some(f) = self.on_change { r = r.on_change(move |v, w, cx| f(*v, w, cx)); }
        let mut col = div().flex().flex_col().gap(px(2.0)).child(r);
        if let Some(h) = self.help {
            col = col.child(div().pl(px(24.0)).text_size(TypeScale::S100.px()).text_color(cx.pajamas().text_subtle.hsla()).child(h));
        }
        col.into_any_element()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlFormRadioOption { pub label: SharedString, pub disabled: bool }

impl GlFormRadioOption {
    pub fn new(label: impl Into<SharedString>) -> Self { Self { label: label.into(), disabled: false } }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
}

/// Pajamas radio button group wrapping `gpui_kit::component::radio::RadioGroup` with arrow navigation.
pub struct GlFormRadioGroup {
    id: ElementId,
    legend: Option<SharedString>,
    options: Vec<GlFormRadioOption>,
    selected_index: Option<usize>,
    layout: Axis,
    disabled: bool,
    on_change: Option<RadioIndexCb>,
}

impl GlFormRadioGroup {
    pub fn new(id: impl Into<ElementId>, options: Vec<GlFormRadioOption>, selected_index: Option<usize>) -> Self {
        Self { id: id.into(), legend: None, options, selected_index, layout: Axis::Vertical, disabled: false, on_change: None }
    }
    pub fn legend(mut self, l: impl Into<SharedString>) -> Self { self.legend = Some(l.into()); self }
    pub fn horizontal(mut self) -> Self { self.layout = Axis::Horizontal; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn on_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let mut rg = RadioGroup::new(ElementId::NamedChild(self.id.clone().into(), "rg".into()))
            .layout(self.layout).selected_index(self.selected_index).disabled(self.disabled);
        for (ix, opt) in self.options.into_iter().enumerate() {
            rg = rg.child(Radio::new(ElementId::NamedChild(self.id.clone().into(), format!("r-{ix}").into()))
                .label(opt.label).disabled(opt.disabled));
        }
        if let Some(cb) = self.on_change { rg = rg.on_change(move |ix, w, cx| cb(*ix, w, cx)); }
        let mut wrap = div().id(self.id).flex().flex_col().gap(px(SpacingScale::S2));
        if let Some(l) = self.legend {
            wrap = wrap.child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Semibold.weight())
                .text_color(cx.pajamas().text_heading.hsla()).child(l));
        }
        wrap.child(rg).into_any_element()
    }
}
