//! Pajamas `GlModal` routed via `window.open_dialog` / `window.open_alert_dialog`.
//!
//! Preserves `window.has_active_dialog(cx)` and `window.close_all_dialogs(cx)`,
//! avoids conflicting nested `Presence`, and enforces a mandatory `dismissible: bool` guard.

use std::rc::Rc;

use gpui_kit::{
    component::{button::ButtonVariant, dialog::DialogEntrance, WindowExt as _},
    div, px, AnyElement, App, ClickEvent, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::SpacingScale;

use super::button::{GlButton, GlButtonCategory, GlButtonVariant};

type BodyBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type ActionCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) -> bool>;
type CloseCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type StatePred = Rc<dyn Fn(&App) -> bool>;

/// Pajamas modal width tiers (`Sm 400px`, `Md 512px`, `Lg 768px`, `Xl 98%`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlModalSize { Sm, #[default] Md, Lg, Xl }

impl GlModalSize {
    pub fn resolve_width_px(self, viewport_width_px: f32) -> f32 {
        match self {
            Self::Sm => 400.0,
            Self::Md => 512.0,
            Self::Lg => 768.0,
            Self::Xl => (viewport_width_px * 0.98).clamp(768.0, 1440.0),
        }
    }
}

/// Dialog root semantics (`Default` -> `open_dialog`, `Alert`/`Confirm` -> `open_alert_dialog`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlModalVariant { #[default] Default, Alert, Confirm }

#[derive(Clone)]
pub struct GlModalAction {
    pub label: SharedString,
    pub variant: GlButtonVariant,
    pub on_click: ActionCb,
    pub disabled: Option<StatePred>,
    pub loading: Option<StatePred>,
}

/// Pajamas modal configuration routed into `gpui_kit::component::Root`'s dialog layer.
#[derive(Clone)]
pub struct GlModal {
    title: SharedString,
    description: Option<SharedString>,
    size: GlModalSize,
    variant: GlModalVariant,
    dismissible: bool,
    centered: bool,
    body: Option<BodyBuilder>,
    primary: Option<GlModalAction>,
    secondary: Option<GlModalAction>,
    cancel_label: Option<SharedString>,
    on_close: Option<CloseCb>,
}

impl GlModal {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(), description: None, size: GlModalSize::Md,
            variant: GlModalVariant::Default, dismissible: true, centered: true,
            body: None, primary: None, secondary: None, cancel_label: None, on_close: None,
        }
    }
    pub fn description(mut self, text: impl Into<SharedString>) -> Self { self.description = Some(text.into()); self }
    pub fn size(mut self, size: GlModalSize) -> Self { self.size = size; self }
    pub fn variant(mut self, variant: GlModalVariant) -> Self { self.variant = variant; self }
    /// Mandatory dismissal guard: when `false`, disables Esc, backdrop click, and close button.
    pub fn dismissible(mut self, dismissible: bool) -> Self { self.dismissible = dismissible; self }
    pub fn centered(mut self, centered: bool) -> Self { self.centered = centered; self }
    pub fn is_dismissible(&self) -> bool { self.dismissible }
    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self { self.cancel_label = Some(label.into()); self }
    pub fn body(mut self, build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.body = Some(Rc::new(build)); self
    }
    pub fn primary_action(
        mut self, label: impl Into<SharedString>, variant: GlButtonVariant,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.primary = Some(GlModalAction {
            label: label.into(), variant, on_click: Rc::new(on_click), disabled: None, loading: None,
        });
        self
    }
    pub fn primary_disabled_when(mut self, f: impl Fn(&App) -> bool + 'static) -> Self {
        if let Some(p) = &mut self.primary { p.disabled = Some(Rc::new(f)); }
        self
    }
    pub fn primary_loading_when(mut self, f: impl Fn(&App) -> bool + 'static) -> Self {
        if let Some(p) = &mut self.primary { p.loading = Some(Rc::new(f)); }
        self
    }
    pub fn secondary_action(
        mut self, label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.secondary = Some(GlModalAction {
            label: label.into(), variant: GlButtonVariant::Default, on_click: Rc::new(on_click),
            disabled: None, loading: None,
        });
        self
    }
    pub fn on_close(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f)); self
    }

    /// Open this modal through `window.open_dialog` / `open_alert_dialog`.
    pub fn open(self, window: &mut Window, cx: &mut App) {
        let vw = f32::from(window.viewport_size().width).max(800.0);
        let width_px = self.size.resolve_width_px(vw);
        let entrance = if cx.reduce_motion() { DialogEntrance::None } else { DialogEntrance::Fade };
        let dismissible = self.dismissible;

        match self.variant {
            GlModalVariant::Default => window.open_dialog(cx, move |mut dlg, window, cx| {
                dlg = dlg.width(px(width_px)).title(self.title.clone()).entrance(entrance)
                    .close_button(dismissible).overlay_closable(dismissible).keyboard(dismissible);
                if self.centered { dlg = dlg.centered(); }
                if !dismissible { dlg = dlg.on_cancel(|_, _, _| false); }
                if let Some(cb) = self.on_close.clone() { dlg = dlg.on_close(move |ev, w, cx| cb(ev, w, cx)); }
                if let Some(desc) = &self.description { dlg = dlg.child(div().mb(px(SpacingScale::S3)).child(desc.clone())); }
                if let Some(body) = &self.body {
                    dlg = dlg.child(div().id("gl-modal-body-scroll").max_h(px(480.0)).overflow_y_scroll().child(body(window, cx)));
                }
                if let Some(footer) = build_footer(&self, cx) { dlg = dlg.footer(footer); }
                dlg
            }),
            GlModalVariant::Alert | GlModalVariant::Confirm => {
                let is_confirm = matches!(self.variant, GlModalVariant::Confirm);
                window.open_alert_dialog(cx, move |mut alert, window, cx| {
                    if is_confirm { alert = alert.confirm(); }
                    alert = alert.width(px(width_px)).title(self.title.clone()).entrance(entrance)
                        .close_button(dismissible).keyboard(dismissible)
                        .show_cancel(dismissible && (is_confirm || self.cancel_label.is_some()));
                    if self.centered { alert = alert.centered(); }
                    if let Some(desc) = &self.description { alert = alert.description(desc.clone()); }
                    if let Some(cancel) = &self.cancel_label { alert = alert.cancel_text(cancel.clone()); }
                    if !dismissible { alert = alert.on_cancel(|_, _, _| false); }
                    if let Some(pri) = &self.primary {
                        let cb = pri.on_click.clone();
                        let v = match pri.variant { GlButtonVariant::Danger => ButtonVariant::Danger, _ => ButtonVariant::Primary };
                        alert = alert.ok_text(pri.label.clone()).ok_variant(v).on_ok(move |ev, w, cx| cb(ev, w, cx));
                    }
                    if let Some(cb) = self.on_close.clone() { alert = alert.on_close(move |ev, w, cx| cb(ev, w, cx)); }
                    if let Some(body) = &self.body {
                        alert = alert.child(div().id("gl-alert-body-scroll").max_h(px(480.0)).overflow_y_scroll().child(body(window, cx)));
                    }
                    alert
                });
            }
        }
    }
}

fn build_footer(modal: &GlModal, cx: &App) -> Option<AnyElement> {
    if modal.primary.is_none() && modal.secondary.is_none() && modal.cancel_label.is_none() { return None; }
    let mut row = div().flex().items_center().justify_end().gap(px(SpacingScale::S3));
    if modal.dismissible && let Some(cancel) = &modal.cancel_label {
        row = row.child(
            GlButton::new("gl-modal-cancel").label(cancel.clone()).category(GlButtonCategory::Secondary)
                .on_click(|_, w, cx| w.close_dialog(cx)).render(cx),
        );
    }
    if let Some(sec) = &modal.secondary {
        let cb = sec.on_click.clone();
        row = row.child(
            GlButton::new("gl-modal-secondary").label(sec.label.clone()).variant(sec.variant)
                .category(GlButtonCategory::Secondary)
                .on_click(move |ev, w, cx| if cb(ev, w, cx) { w.close_dialog(cx); }).render(cx),
        );
    }
    if let Some(pri) = &modal.primary {
        let cb = pri.on_click.clone();
        let disabled = pri.disabled.as_ref().is_some_and(|f| f(cx));
        let loading = pri.loading.as_ref().is_some_and(|f| f(cx));
        row = row.child(
            GlButton::new("gl-modal-primary").label(pri.label.clone()).variant(pri.variant)
                .category(GlButtonCategory::Primary).disabled(disabled).loading(loading)
                .on_click(move |ev, w, cx| if cb(ev, w, cx) { w.close_dialog(cx); }).render(cx),
        );
    }
    Some(row.into_any_element())
}
