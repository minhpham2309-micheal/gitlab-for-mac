//! Pajamas `GlModal` routed via `window.open_dialog` / `window.open_alert_dialog`.
//!
//! Preserves `window.has_active_dialog(cx)` and `window.close_all_dialogs(cx)`,
//! avoids conflicting nested `Presence`, and enforces a mandatory `dismissible: bool` guard.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

static MODAL_SEQ: AtomicU64 = AtomicU64::new(1);

use gpui_kit::{
    component::{dialog::DialogEntrance, WindowExt as _},
    div, px, AnyElement, App, ClickEvent, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled, Window,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, ShadowLevel, SpacingScale};
use crate::gpui_app::pajamas::tokens::{ActivePajamasTokens as _, PajamasTokens};

use super::button::{GlButton, GlButtonCategory, GlButtonVariant};

type BodyBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type ActionCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) -> bool>;
type CloseCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type StatePred = Rc<dyn Fn(&App) -> bool>;

/// Pajamas modal width tiers (`Sm 512px`, `Md 768px`, `Lg 990px`, `Xl 98%`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlModalSize { Sm, #[default] Md, Lg, Xl }

impl GlModalSize {
    pub fn resolve_width_px(self, viewport_width_px: f32) -> f32 {
        match self {
            Self::Sm => 512.0, Self::Md => 768.0, Self::Lg => 990.0,
            Self::Xl => (viewport_width_px * 0.98).clamp(990.0, 1440.0),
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

impl GlModalAction {
    fn new(
        label: impl Into<SharedString>,
        variant: GlButtonVariant,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        Self { label: label.into(), variant, on_click: Rc::new(on_click), disabled: None, loading: None }
    }
    fn is_disabled(&self, cx: &App) -> bool { self.disabled.as_ref().is_some_and(|f| f(cx)) }
    fn is_loading(&self, cx: &App) -> bool { self.loading.as_ref().is_some_and(|f| f(cx)) }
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
            title: title.into(), description: None, size: GlModalSize::Md, variant: GlModalVariant::Default,
            dismissible: true, centered: true, body: None, primary: None, secondary: None,
            cancel_label: None, on_close: None,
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
    pub fn body(mut self, build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self { self.body = Some(Rc::new(build)); self }
    pub fn primary_action(mut self, label: impl Into<SharedString>, variant: GlButtonVariant, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static) -> Self {
        self.primary = Some(GlModalAction::new(label, variant, on_click)); self
    }
    pub fn primary_disabled_when(mut self, f: impl Fn(&App) -> bool + 'static) -> Self { if let Some(p) = &mut self.primary { p.disabled = Some(Rc::new(f)); } self }
    pub fn primary_loading_when(mut self, f: impl Fn(&App) -> bool + 'static) -> Self { if let Some(p) = &mut self.primary { p.loading = Some(Rc::new(f)); } self }
    pub fn secondary_action(mut self, label: impl Into<SharedString>, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static) -> Self {
        self.secondary = Some(GlModalAction::new(label, GlButtonVariant::Default, on_click)); self
    }
    pub fn on_close(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_close = Some(Rc::new(f)); self }
    fn shows_cancel(&self, is_confirm: bool) -> bool { self.dismissible && (is_confirm || self.cancel_label.is_some()) }

    /// Open this modal through `window.open_dialog` / `open_alert_dialog`.
    pub fn open(self, window: &mut Window, cx: &mut App) {
        let vw = f32::from(window.viewport_size().width).max(800.0);
        let width_px = self.size.resolve_width_px(vw);
        let entrance = if cx.reduce_motion() { DialogEntrance::None } else { DialogEntrance::Fade };
        let dismissible = self.dismissible;
        let seq = MODAL_SEQ.fetch_add(1, Ordering::Relaxed);
        let closed_once = Rc::new(Cell::new(false));
        let fire_close: Option<CloseCb> = self.on_close.clone().map(|cb| {
            let guard = closed_once.clone();
            Rc::new(move |ev: &ClickEvent, w: &mut Window, cx: &mut App| {
                if !guard.replace(true) {
                    cb(ev, w, cx);
                }
            }) as CloseCb
        });

        match self.variant {
            GlModalVariant::Default => window.open_dialog(cx, move |dlg, window, cx| {
                let mut dlg = apply_modal_surface(dlg, cx.pajamas_is_dark())
                    .width(px(width_px)).title(self.title.clone()).entrance(entrance)
                    .close_button(dismissible).overlay_closable(dismissible).keyboard(dismissible);
                if self.centered { dlg = dlg.centered(); }
                if !dismissible { dlg = dlg.on_cancel(|_, _, _| false); }
                if let Some(cb) = fire_close.clone() { dlg = dlg.on_close(move |ev, w, cx| cb(ev, w, cx)); }
                if let Some(desc) = &self.description { dlg = dlg.child(div().mb(px(SpacingScale::S3)).child(desc.clone())); }
                if let Some(body) = &self.body {
                    dlg = dlg.child(
                        div().id(SharedString::from(format!("gl-modal-body-{seq}"))).max_h(px(480.0))
                            .overflow_y_scroll().child(body(window, cx)),
                    );
                }
                if let Some(footer) = build_footer(&self, seq, false, &fire_close, window, cx) { dlg = dlg.footer(footer); }
                dlg
            }),
            GlModalVariant::Alert | GlModalVariant::Confirm => {
                let is_confirm = matches!(self.variant, GlModalVariant::Confirm);
                window.open_alert_dialog(cx, move |alert, window, cx| {
                    let mut alert = apply_modal_surface(alert, cx.pajamas_is_dark());
                    if is_confirm { alert = alert.confirm(); }
                    alert = alert.width(px(width_px)).title(self.title.clone()).entrance(entrance)
                        .close_button(dismissible).keyboard(dismissible)
                        .show_cancel(self.shows_cancel(is_confirm));
                    if self.centered { alert = alert.centered(); }
                    if let Some(desc) = &self.description { alert = alert.description(desc.clone()); }
                    if let Some(cancel) = &self.cancel_label { alert = alert.cancel_text(cancel.clone()); }
                    if !dismissible { alert = alert.on_cancel(|_, _, _| false); }
                    if let Some(pri) = &self.primary {
                        let pri = pri.clone();
                        alert = alert.on_ok(move |ev, w, cx| {
                            !pri.is_disabled(cx) && !pri.is_loading(cx) && (pri.on_click)(ev, w, cx)
                        });
                    }
                    if let Some(cb) = fire_close.clone() { alert = alert.on_close(move |ev, w, cx| cb(ev, w, cx)); }
                    if let Some(body) = &self.body {
                        alert = alert.child(
                            div().id(SharedString::from(format!("gl-alert-body-{seq}"))).max_h(px(480.0))
                                .overflow_y_scroll().child(body(window, cx)),
                        );
                    }
                    if let Some(footer) = build_footer(&self, seq, is_confirm, &fire_close, window, cx) { alert = alert.footer(footer); }
                    alert
                });
            }
        }
    }
}

fn apply_modal_surface<E: Styled>(el: E, dark: bool) -> E {
    let t = PajamasTokens::for_mode(dark);
    el.bg(t.bg_overlap.hsla()).text_color(t.text_default.hsla()).border_0()
        .rounded(BorderRadius::Xl2.px()).shadow(ShadowLevel::Lg.box_shadows(dark))
}

fn render_modal_action(
    id: SharedString, action: &GlModalAction, category: GlButtonCategory,
    on_close: &Option<CloseCb>, window: &mut Window, cx: &mut App,
) -> AnyElement {
    let (cb, close_cb) = (action.on_click.clone(), on_close.clone());
    GlButton::new(id)
        .label(action.label.clone()).variant(action.variant).category(category)
        .disabled(action.is_disabled(cx)).loading(action.is_loading(cx))
        .on_click(move |ev, w, cx| {
            if cb(ev, w, cx) {
                if let Some(on_close) = &close_cb { on_close(ev, w, cx); }
                w.close_dialog(cx);
            }
        })
        .render_focusable(window, cx)
}

fn build_footer(
    modal: &GlModal, seq: u64, is_confirm: bool,
    on_close: &Option<CloseCb>, window: &mut Window, cx: &mut App,
) -> Option<AnyElement> {
    let show_cancel = modal.shows_cancel(is_confirm);
    if modal.primary.is_none() && modal.secondary.is_none() && !show_cancel { return None; }
    let mut row = div().flex().items_center().justify_end().gap(px(SpacingScale::S3));
    if show_cancel {
        let label = modal.cancel_label.clone().unwrap_or_else(|| SharedString::from("Cancel"));
        let close_cb = on_close.clone();
        row = row.child(
            GlButton::new(SharedString::from(format!("gl-modal-{seq}-cancel")))
                .label(label).category(GlButtonCategory::Secondary)
                .on_click(move |ev, w, cx| {
                    if let Some(on_close) = &close_cb { on_close(ev, w, cx); }
                    w.close_dialog(cx);
                })
                .render_focusable(window, cx),
        );
    }
    if let Some(sec) = &modal.secondary {
        row = row.child(render_modal_action(format!("gl-modal-{seq}-secondary").into(), sec, GlButtonCategory::Secondary, on_close, window, cx));
    }
    if let Some(pri) = &modal.primary {
        row = row.child(render_modal_action(format!("gl-modal-{seq}-primary").into(), pri, GlButtonCategory::Primary, on_close, window, cx));
    }
    Some(row.into_any_element())
}
