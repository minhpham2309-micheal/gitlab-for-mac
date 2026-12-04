//! GPUI AccessKit semantics facade (`PajamasA11yExt`) and visually-hidden `sr_only()` utility.
//!
//! Bridges exclusively onto GPUI's native public AccessKit methods (`.role()`, `.aria_label()`,
//! `.aria_description()`, `.aria_selected()`, `.aria_expanded()`, `.aria_toggled()`,
//! `.aria_orientation()`, `.aria_keyshortcuts()`, `.aria_level()`, `.aria_position_in_set()`,
//! `.aria_size_of_set()`).

use gpui_kit::{
    div, px, AnyElement, Div, InteractiveElement as _, IntoElement as _, Orientation, Role,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Toggled,
};

/// Ergonomic Pajamas accessibility builder methods backed by real GPUI AccessKit attributes.
pub trait PajamasA11yExt: Sized {
    /// Apply button role, accessible label, and optional pressed toggle state.
    fn gl_button_a11y(self, label: impl Into<SharedString>, pressed: Option<bool>) -> Self;
    /// Apply tab role, label, selected state, and 1-based `(position, set_size)`.
    fn gl_tab_a11y(self, label: impl Into<SharedString>, selected: bool, pos: usize, size: usize) -> Self;
    /// Apply disclosure / accordion trigger role, label, and expanded state.
    fn gl_disclosure_a11y(self, label: impl Into<SharedString>, expanded: bool) -> Self;
    /// Apply checkbox / switch semantics with tri-state [`Toggled`] support.
    fn gl_toggle_a11y(self, role: Role, label: impl Into<SharedString>, toggled: Toggled) -> Self;
    /// Apply landmark region role + accessible name + optional keyboard shortcut hint.
    fn gl_landmark_a11y(self, role: Role, label: impl Into<SharedString>, shortcut: Option<&'static str>) -> Self;
    /// Apply toolbar / tablist / listbox container role and orientation.
    fn gl_group_a11y(self, role: Role, label: impl Into<SharedString>, orientation: Orientation) -> Self;
}

impl PajamasA11yExt for Stateful<Div> {
    fn gl_button_a11y(self, label: impl Into<SharedString>, pressed: Option<bool>) -> Self {
        let el = self.role(Role::Button).aria_label(label);
        match pressed {
            Some(true) => el.aria_toggled(Toggled::True),
            Some(false) => el.aria_toggled(Toggled::False),
            None => el,
        }
    }

    fn gl_tab_a11y(self, label: impl Into<SharedString>, selected: bool, pos: usize, size: usize) -> Self {
        self.role(Role::Tab)
            .aria_label(label)
            .aria_selected(selected)
            .aria_position_in_set(pos.max(1))
            .aria_size_of_set(size.max(1))
    }

    fn gl_disclosure_a11y(self, label: impl Into<SharedString>, expanded: bool) -> Self {
        self.role(Role::Button).aria_label(label).aria_expanded(expanded)
    }

    fn gl_toggle_a11y(self, role: Role, label: impl Into<SharedString>, toggled: Toggled) -> Self {
        self.role(role).aria_label(label).aria_toggled(toggled)
    }

    fn gl_landmark_a11y(self, role: Role, label: impl Into<SharedString>, shortcut: Option<&'static str>) -> Self {
        let el = self.role(role).aria_label(label);
        if let Some(ks) = shortcut { el.aria_keyshortcuts(ks) } else { el }
    }

    fn gl_group_a11y(self, role: Role, label: impl Into<SharedString>, orientation: Orientation) -> Self {
        self.role(role).aria_label(label).aria_orientation(orientation)
    }
}

/// Visually hidden screen-reader-only announcement element (`sr-only` / `.gl-sr-only`).
pub fn sr_only(id: impl Into<gpui_kit::ElementId>, label: impl Into<SharedString>) -> AnyElement {
    div()
        .id(id)
        .w(px(1.0))
        .h(px(1.0))
        .overflow_hidden()
        .opacity(0.0)
        .role(Role::Label)
        .aria_label(label)
        .into_any_element()
}
