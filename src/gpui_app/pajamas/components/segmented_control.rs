//! Pajamas `GlSegmentedControl` (2–5 mutually exclusive equal-width options
//! with Left/Right keyboard stepping and disabled option skipping).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Single option inside [`GlSegmentedControl`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlSegmentedOption {
    pub value: SharedString,
    pub label: SharedString,
    pub icon: Option<SharedString>,
    pub disabled: bool,
}

impl GlSegmentedOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { value: value.into(), label: label.into(), icon: None, disabled: false }
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self { self.icon = Some(icon.into()); self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
}

/// Move active selection left (`-1`) or right (`+1`), skipping disabled options.
pub fn step_segmented_value(
    options: &[GlSegmentedOption],
    current: &str,
    delta: isize,
) -> Option<SharedString> {
    if options.is_empty() {
        return None;
    }
    let len = options.len() as isize;
    let start = options
        .iter()
        .position(|o| o.value.as_ref() == current)
        .unwrap_or(0) as isize;
    for step in 1..=len {
        let idx = (start + delta.signum() * step).rem_euclid(len) as usize;
        if !options[idx].disabled {
            return Some(options[idx].value.clone());
        }
    }
    None
}

type ChangeCb = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Pajamas segmented control ensuring exactly one enabled option is selected.
#[derive(Clone)]
pub struct GlSegmentedControl {
    id: ElementId,
    options: Vec<GlSegmentedOption>,
    selected: SharedString,
    on_change: Option<ChangeCb>,
}

impl GlSegmentedControl {
    pub fn new(
        id: impl Into<ElementId>,
        options: Vec<GlSegmentedOption>,
        selected: impl Into<SharedString>,
    ) -> Self {
        Self { id: id.into(), options, selected: selected.into(), on_change: None }
    }

    pub fn on_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn active_value(&self) -> Option<&str> {
        if self.options.iter().any(|o| !o.disabled && o.value == self.selected) {
            Some(self.selected.as_ref())
        } else {
            self.options.iter().find(|o| !o.disabled).map(|o| o.value.as_ref())
        }
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let active = self.active_value().unwrap_or("").to_string();
        let mut group = div()
            .id(self.id.clone())
            .p(px(2.0))
            .rounded(BorderRadius::Md.px())
            .border_1()
            .border_color(t.border_default.hsla())
            .bg(t.bg_subtle.hsla())
            .flex()
            .items_center()
            .gap(px(2.0));

        for (idx, opt) in self.options.into_iter().enumerate() {
            let is_selected = opt.value.as_ref() == active;
            let opt_id = ElementId::NamedChild(self.id.clone().into(), format!("seg-{idx}").into());
            let fg = if is_selected { t.text_strong.hsla() } else { t.text_subtle.hsla() };
            let mut item = div()
                .id(opt_id)
                .flex_1()
                .h(px(26.0))
                .px(px(SpacingScale::S3))
                .rounded(BorderRadius::Sm.px())
                .text_size(TypeScale::S200.px())
                .font_weight(if is_selected {
                    FontWeightToken::Semibold.weight()
                } else {
                    FontWeightToken::Normal.weight()
                })
                .text_color(fg)
                .flex()
                .items_center()
                .justify_center()
                .gap(px(SpacingScale::S2));

            if is_selected {
                item = item.bg(t.bg_default.hsla());
            }
            if let Some(icon) = opt.icon {
                item = item.child(GlIcon::new(icon).size(GlIconSize::Px14).color(fg).build(cx));
            }
            item = item.child(opt.label);

            if opt.disabled {
                item = item.opacity(0.45);
            } else {
                item = item.cursor_pointer();
                if let Some(ref cb) = self.on_change {
                    let cb = cb.clone();
                    let val = opt.value.clone();
                    item = item.on_click(move |_, w, cx| cb(val.as_ref(), w, cx));
                }
            }
            group = group.child(item);
        }
        group.into_any_element()
    }
}
