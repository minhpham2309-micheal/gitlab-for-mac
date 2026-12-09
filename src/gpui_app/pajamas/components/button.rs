//! Pajamas `GlButton` (`8px` radius, `14px` sm/md, weight `400`, `disabled`/`selected`/`active`/`focus`, count badge).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, FocusHandle, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, MouseButton, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Toggled, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::badge::{GlBadge, GlBadgeVariant};
pub use super::button_colors::{resolve_button_colors, resolve_disabled_button_colors, ButtonColors};
use super::{child_id, keyed_focus_handle, tooltip::GlTooltip};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlButtonCategory { #[default] Primary, Secondary, Tertiary }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlButtonVariant { #[default] Default, Confirm, Danger, Dashed, Link, Reset }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlButtonSize { Small, #[default] Medium }

impl GlButtonSize {
    pub const fn height_px(self) -> f32 {
        match self { Self::Small => 24.0, Self::Medium => 32.0 }
    }

    pub const fn pad_x_px(self) -> f32 {
        match self { Self::Small => SpacingScale::S3, Self::Medium => SpacingScale::S4 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlButtonGroupEdge { #[default] Alone, First, Middle, Last }

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas button primitive supporting loading, selected, disabled, count badge, icons, and focus ring.
#[derive(Clone)]
pub struct GlButton {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<SharedString>,
    trailing_icon: Option<SharedString>,
    count: Option<SharedString>,
    category: GlButtonCategory,
    variant: GlButtonVariant,
    size: GlButtonSize,
    group_edge: GlButtonGroupEdge,
    disabled: bool,
    loading: bool,
    selected: bool,
    full_width: bool,
    ellipsis: bool,
    tooltip: Option<SharedString>,
    aria_label: Option<SharedString>,
    aria_toggled: Option<Toggled>,
    focus_handle: Option<FocusHandle>,
    on_click: Option<ClickCb>,
}

impl GlButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(), label: None, icon: None, trailing_icon: None, count: None,
            category: GlButtonCategory::Primary, variant: GlButtonVariant::Default,
            size: GlButtonSize::Medium, group_edge: GlButtonGroupEdge::Alone,
            disabled: false, loading: false, selected: false, full_width: false, ellipsis: false,
            tooltip: None, aria_label: None, aria_toggled: None, focus_handle: None, on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self { self.label = Some(label.into()); self }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn trailing_icon(mut self, name: impl Into<SharedString>) -> Self { self.trailing_icon = Some(name.into()); self }
    pub fn count(mut self, count: impl Into<SharedString>) -> Self { self.count = Some(count.into()); self }
    pub fn category(mut self, c: GlButtonCategory) -> Self { self.category = c; self }
    pub fn variant(mut self, v: GlButtonVariant) -> Self { self.variant = v; self }
    pub fn size(mut self, s: GlButtonSize) -> Self { self.size = s; self }
    pub fn group_edge(mut self, edge: GlButtonGroupEdge) -> Self { self.group_edge = edge; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn loading(mut self, l: bool) -> Self { self.loading = l; self }
    pub fn selected(mut self, s: bool) -> Self { self.selected = s; self }
    pub fn full_width(mut self, f: bool) -> Self { self.full_width = f; self }
    pub fn ellipsis(mut self, e: bool) -> Self { self.ellipsis = e; self }
    pub fn tooltip(mut self, tip: impl Into<SharedString>) -> Self { self.tooltip = Some(tip.into()); self }
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self { self.aria_label = Some(label.into()); self }
    pub fn aria_toggled(mut self, toggled: Toggled) -> Self { self.aria_toggled = Some(toggled); self }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    /// Render with a window-keyed `FocusHandle` so keyboard focus activates [`FocusRing`].
    pub fn render_focusable(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let fh = keyed_focus_handle(&self.id, "fh", self.focus_handle.take(), window, cx);
        self.focus_handle(fh).render(cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let inactive = self.disabled || self.loading;
        let colors = if self.disabled {
            resolve_disabled_button_colors(self.category, self.variant, dark)
        } else {
            resolve_button_colors(self.category, self.variant, self.selected, dark)
        };
        let is_link = self.variant == GlButtonVariant::Link;
        let has_label = self.label.is_some();
        let icon_only = !has_label && self.count.is_none()
            && (self.icon.is_some() || self.trailing_icon.is_some() || self.loading);
        let h = px(self.size.height_px());

        let mut el = div()
            .id(self.id.clone())
            .role(Role::Button)
            .flex_shrink_0()
            .bg(colors.bg)
            .text_color(colors.fg)
            .text_size(TypeScale::S300.px())
            .font_weight(FontWeightToken::Normal.weight())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(SpacingScale::S2));

        el = if is_link {
            el.border_0().px_0().underline()
        } else {
            let r = BorderRadius::Lg.px();
            let el = match self.group_edge {
                GlButtonGroupEdge::Alone => el.rounded(r),
                GlButtonGroupEdge::First => el.rounded_l(r).rounded_r_none(),
                GlButtonGroupEdge::Middle => el.rounded_none(),
                GlButtonGroupEdge::Last => el.rounded_r(r).rounded_l_none(),
            }
            .h(h)
            .border_1()
            .border_color(colors.border);
            if icon_only { el.w(h) } else { el.px(px(self.size.pad_x_px())) }
        };
        if self.full_width { el = el.w_full(); }
        if let Some(lbl) = self.aria_label { el = el.aria_label(lbl); }
        if let Some(toggled) = self.aria_toggled { el = el.aria_toggled(toggled); }
        if let Some(tip) = self.tooltip {
            el = el.tooltip(move |w, cx| GlTooltip::new(tip.clone()).build(w, cx));
        }

        if !inactive {
            el = el.on_any_mouse_down(|_, window, _| window.prevent_default());
            if let Some(fh) = &self.focus_handle {
                el = el.track_focus(fh).focus(move |s| s.shadow(FocusRing::shadows(dark)));
            }
            el = el
                .cursor_pointer()
                .hover(move |s| {
                    let s = s.bg(colors.bg_hover).border_color(colors.border_hover).text_color(colors.fg_hover);
                    if is_link { s.underline() } else { s }
                })
                .active(move |s| s.bg(colors.bg_active).border_color(colors.border_active).text_color(colors.fg_active));
            if let Some(cb) = self.on_click {
                let key_cb = cb.clone();
                el = el
                    .on_click(move |ev, window, cx| {
                        cx.stop_propagation();
                        cb(ev, window, cx);
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            key_cb(&ClickEvent::default(), window, cx);
                        }
                    });
            }
        } else {
            el = el.on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            });
        }

        if self.loading {
            el = el.child(GlLoadingIcon::new(child_id(&self.id, "spinner")).size(GlLoadingSize::Sm).color(colors.fg).render(cx));
        }
        // Keep leading icon when a label is present; only replace it with spinner when icon-only.
        if let Some(icon_name) = self.icon.filter(|_| !self.loading || has_label) {
            el = el.child(GlIcon::new(icon_name).size(GlIconSize::Px16).color(colors.fg).build(cx));
        }
        if let Some(label) = self.label {
            let mut lbl = div().child(label);
            if self.ellipsis || self.full_width { lbl = lbl.min_w_0().truncate(); }
            el = el.child(lbl);
        }
        if let Some(count) = self.count {
            el = el.child(GlBadge::new(child_id(&self.id, "count")).label(count).variant(GlBadgeVariant::Neutral).render(cx));
        }
        if let Some(t_icon) = self.trailing_icon {
            el = el.child(GlIcon::new(t_icon).size(GlIconSize::Px16).color(colors.fg).build(cx));
        }
        el.test_support().into_any_element()
    }
}
