//! Focus management (`FocusReturnHandle`, `SkipLink`) and roving keyboard navigation
//! (`RovingFocusGroup`) implementing Pajamas Accessibility focus & keyboard standards.

use gpui_kit::{
    div, px, AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement as _,
    KeyDownEvent, ParentElement as _, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Captures the currently focused [`FocusHandle`] before opening a modal, drawer, or popover,
/// and restores keyboard focus back to that trigger element when the overlay closes.
#[derive(Clone, Default)]
pub struct FocusReturnHandle {
    previous: Option<FocusHandle>,
}

impl FocusReturnHandle {
    /// Capture whatever element currently holds focus in `window`.
    pub fn capture(window: &Window, cx: &App) -> Self {
        Self { previous: window.focused(cx) }
    }

    /// Construct from an explicit trigger [`FocusHandle`].
    pub fn from_handle(handle: FocusHandle) -> Self {
        Self { previous: Some(handle) }
    }

    /// Returns whether a return target was captured.
    pub fn has_target(&self) -> bool { self.previous.is_some() }

    /// Restore keyboard focus to the captured trigger element, if still present.
    pub fn restore(self, window: &mut Window, cx: &mut App) -> bool {
        if let Some(handle) = self.previous {
            window.focus(&handle, cx);
            true
        } else {
            false
        }
    }
}

/// Axis along which arrow keys move inside a [`RovingFocusGroup`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RovingOrientation { #[default] Horizontal, Vertical, Both }

/// Normalized navigation command for roving focus widgets (Tabs, Radio, Menu, Listbox, Toolbar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RovingMove { Prev, Next, First, Last }

/// Pure wrap-around roving focus helper skipping disabled items.
#[derive(Debug, Clone, Copy)]
pub struct RovingFocusGroup {
    pub orientation: RovingOrientation,
    pub wrap: bool,
}

impl Default for RovingFocusGroup {
    fn default() -> Self { Self { orientation: RovingOrientation::Horizontal, wrap: true } }
}

impl RovingFocusGroup {
    pub const fn new(orientation: RovingOrientation) -> Self { Self { orientation, wrap: true } }
    pub const fn wrap(mut self, wrap: bool) -> Self { self.wrap = wrap; self }

    /// Map a GPUI [`KeyDownEvent`] to a [`RovingMove`] respecting group orientation.
    pub fn move_for_key(&self, ev: &KeyDownEvent) -> Option<RovingMove> {
        let key = ev.keystroke.key.as_str();
        match key {
            "home" => Some(RovingMove::First),
            "end" => Some(RovingMove::Last),
            "left" if matches!(self.orientation, RovingOrientation::Horizontal | RovingOrientation::Both) => Some(RovingMove::Prev),
            "right" if matches!(self.orientation, RovingOrientation::Horizontal | RovingOrientation::Both) => Some(RovingMove::Next),
            "up" if matches!(self.orientation, RovingOrientation::Vertical | RovingOrientation::Both) => Some(RovingMove::Prev),
            "down" if matches!(self.orientation, RovingOrientation::Vertical | RovingOrientation::Both) => Some(RovingMove::Next),
            _ => None,
        }
    }

    /// Compute the next enabled index given `current`, `count`, and an `is_disabled(idx)` predicate.
    pub fn next_index(&self, current: usize, count: usize, mv: RovingMove, is_disabled: impl Fn(usize) -> bool) -> Option<usize> {
        if count == 0 { return None; }
        let cur = current.min(count - 1);
        match mv {
            RovingMove::First => (0..count).find(|&i| !is_disabled(i)),
            RovingMove::Last => (0..count).rev().find(|&i| !is_disabled(i)),
            RovingMove::Next => {
                for step in 1..=count {
                    let cand = if cur + step < count { cur + step }
                    else if self.wrap { (cur + step) % count }
                    else { return None; };
                    if !is_disabled(cand) { return Some(cand); }
                }
                None
            }
            RovingMove::Prev => {
                for step in 1..=count {
                    let cand = if cur >= step { cur - step }
                    else if self.wrap { (cur + count - (step % count)) % count }
                    else { return None; };
                    if !is_disabled(cand) { return Some(cand); }
                }
                None
            }
        }
    }
}

/// Pajamas "Skip to main content" link visible when keyboard-focused.
pub struct SkipLink {
    id: ElementId,
    label: SharedString,
    focus_handle: FocusHandle,
    target_focus: FocusHandle,
}

impl SkipLink {
    pub fn new(id: impl Into<ElementId>, focus_handle: FocusHandle, target_focus: FocusHandle) -> Self {
        Self { id: id.into(), label: "Skip to main content".into(), focus_handle, target_focus }
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self { self.label = label.into(); self }

    pub fn render(self, window: &Window, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let focused = self.focus_handle.is_focused(window);
        let target_click = self.target_focus.clone();
        let target_key = self.target_focus;

        let mut el = div()
            .id(self.id)
            .track_focus(&self.focus_handle)
            .role(Role::Link)
            .aria_label(self.label.clone())
            .cursor_pointer()
            .on_click(move |_, w, cx| w.focus(&target_click, cx))
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    w.focus(&target_key, cx);
                    cx.stop_propagation();
                }
            });

        if focused {
            el = el.px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).rounded(BorderRadius::Md.px())
                .bg(t.btn_confirm_bg.hsla()).text_color(t.btn_confirm_fg.hsla())
                .text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Semibold.weight())
                .border_2().border_color(t.focus_ring_outer.hsla()).child(self.label);
        } else {
            el = el.w(px(1.0)).h(px(1.0)).overflow_hidden().opacity(0.0).child(self.label);
        }
        el.into_any_element()
    }
}
