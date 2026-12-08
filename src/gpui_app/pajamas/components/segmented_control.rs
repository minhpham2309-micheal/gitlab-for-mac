//! Pajamas `GlSegmentedControl` (`GlButtonGroup` of `GlButton`s, wired `step_segmented_value`, `aria-pressed`).

use std::rc::Rc;

use gpui_kit::{
    div, AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement as _,
    KeyDownEvent, ParentElement as _, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Toggled, Window,
};

use crate::gpui_app::pajamas::foundations::FocusRing;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::button::{
    GlButton, GlButtonCategory, GlButtonGroupEdge, GlButtonSize, GlButtonVariant,
};
use super::button_extras::GlButtonGroup;
use super::{child_id, keyed_focus_handle};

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
    let start = options.iter().position(|o| o.value.as_ref() == current).unwrap_or(0) as isize;
    for step in 1..=len {
        let idx = (start + delta.signum() * step).rem_euclid(len) as usize;
        if !options[idx].disabled {
            return Some(options[idx].value.clone());
        }
    }
    None
}

type ChangeCb = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Pajamas segmented control (`GlButtonGroup` of `GlButton`s, Left/Right keyboard stepping, `aria-pressed`).
#[derive(Clone)]
pub struct GlSegmentedControl {
    id: ElementId,
    options: Vec<GlSegmentedOption>,
    selected: SharedString,
    size: GlButtonSize,
    focus_handle: Option<FocusHandle>,
    on_change: Option<ChangeCb>,
}

impl GlSegmentedControl {
    pub fn new(
        id: impl Into<ElementId>,
        options: Vec<GlSegmentedOption>,
        selected: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            options,
            selected: selected.into(),
            size: GlButtonSize::Medium,
            focus_handle: None,
            on_change: None,
        }
    }

    pub fn size(mut self, size: GlButtonSize) -> Self { self.size = size; self }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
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

    pub fn render_focusable(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let fh = keyed_focus_handle(&self.id, "fh", self.focus_handle.take(), window, cx);
        self.focus_handle(fh).render(cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let active = self.active_value().unwrap_or("").to_string();
        let opts_for_keys = self.options.clone();
        let active_for_keys = active.clone();
        let on_change_keys = self.on_change.clone();

        let count = self.options.len();
        let mut buttons = Vec::with_capacity(count);
        for (idx, opt) in self.options.into_iter().enumerate() {
            let is_selected = opt.value.as_ref() == active;
            let edge = match (idx == 0, idx + 1 == count) {
                (true, true) => GlButtonGroupEdge::Alone,
                (true, false) => GlButtonGroupEdge::First,
                (false, true) => GlButtonGroupEdge::Last,
                (false, false) => GlButtonGroupEdge::Middle,
            };
            let pressed = if is_selected { Toggled::True } else { Toggled::False };
            let mut btn = GlButton::new(child_id(&self.id, format!("seg-{idx}")))
                .label(opt.label)
                .variant(GlButtonVariant::Default)
                .category(GlButtonCategory::Primary)
                .size(self.size)
                .group_edge(edge)
                .selected(is_selected)
                .aria_toggled(pressed)
                .disabled(opt.disabled);
            if let Some(icon) = opt.icon {
                btn = btn.icon(icon);
            }
            if !opt.disabled
                && let Some(ref cb) = self.on_change
            {
                let (cb, val) = (cb.clone(), opt.value.clone());
                btn = btn.on_click(move |_, w, cx| cb(val.as_ref(), w, cx));
            }
            buttons.push(btn.render(cx));
        }

        let mut host = div()
            .id(self.id)
            .role(Role::Group)
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                let delta = match ev.keystroke.key.as_str() {
                    "left" | "arrowleft" => Some(-1),
                    "right" | "arrowright" => Some(1),
                    _ => None,
                };
                if let Some(d) = delta
                    && let Some(next) = step_segmented_value(&opts_for_keys, &active_for_keys, d)
                {
                    if let Some(cb) = &on_change_keys {
                        cb(next.as_ref(), w, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .child(GlButtonGroup::new().children(buttons).render(cx));

        if let Some(fh) = &self.focus_handle {
            host = host.track_focus(fh).focus(move |s| s.shadow(FocusRing::shadows(dark)));
        }
        host.into_any_element()
    }
}
