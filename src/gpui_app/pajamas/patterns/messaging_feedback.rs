//! Messaging decision recommender, hardened `DestructiveConfirmModal`, `SaveFeedbackBar`,
//! and `LoadingOrchestrator` (`300ms` anti-flash delay + `200ms` content fade).

use std::rc::Rc;

use gpui_kit::{
    component::{input::{Input, InputState}, WindowExt as _},
    div, px, AnyElement, App, AppContext as _, ClickEvent, ElementId, Entity, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{
    GlAlert, GlAlertVariant, GlButtonVariant, GlModal, GlModalSize, GlModalVariant,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Pajamas messaging component recommended by `decision_trees/messaging.yaml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessagingPattern { Toast, Alert, Banner, BroadcastMessage, Modal, Popover }

/// Input traits for choosing the canonical Pajamas messaging component.
#[derive(Debug, Clone, Copy, Default)]
pub struct MessagingContext {
    pub requires_immediate_decision: bool, pub system_wide_announcement: bool,
    pub promotional_or_onboarding: bool, pub inline_contextual_help: bool, pub transient_confirmation: bool,
}

/// Deterministic Pajamas messaging recommender (`design.gitlab.com/patterns/messaging`).
pub const fn recommend_messaging_pattern(ctx: MessagingContext) -> MessagingPattern {
    if ctx.requires_immediate_decision { return MessagingPattern::Modal; }
    if ctx.system_wide_announcement { return MessagingPattern::BroadcastMessage; }
    if ctx.promotional_or_onboarding { return MessagingPattern::Banner; }
    if ctx.inline_contextual_help { return MessagingPattern::Popover; }
    if ctx.transient_confirmation { return MessagingPattern::Toast; }
    MessagingPattern::Alert
}

/// Destructive confirmation strength tier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DestructiveConfirmTier {
    /// Tier 1: explicit confirmation button with pinned context summary.
    Standard,
    /// Tier 2: requires exact typed name match on both Enter and click.
    TypedName { expected: SharedString },
}

/// Context pinned inside [`DestructiveConfirmModal`] (`Host / Project / Target`).
#[derive(Debug, Clone)]
pub struct DestructiveConfirmSpec {
    pub title: SharedString, pub action_label: SharedString, pub host: SharedString,
    pub project: SharedString, pub target: SharedString, pub detail: Option<SharedString>,
    pub tier: DestructiveConfirmTier,
}

impl DestructiveConfirmSpec {
    pub fn matches_typed(&self, typed: &str) -> bool {
        match &self.tier {
            DestructiveConfirmTier::Standard => true,
            DestructiveConfirmTier::TypedName { expected } => typed.trim() == expected.as_ref(),
        }
    }
}

/// Result of attempting a guarded destructive confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmOutcome { Confirmed, RejectedMismatch, AbortedStaleContext }

/// Caller-supplied guard re-validating `(host_epoch, tab_id, project_epoch, screen)` right before execution.
pub type ConfirmContextGuard = Rc<dyn Fn(&App) -> bool>;
type ConfirmExecCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Pure guarded confirmation evaluator used by both live modal actions and tests.
pub fn evaluate_guarded_confirm(
    spec: &DestructiveConfirmSpec,
    typed: &str,
    guard: &dyn Fn() -> bool,
) -> ConfirmOutcome {
    if !guard() { return ConfirmOutcome::AbortedStaleContext; }
    if !spec.matches_typed(typed) { return ConfirmOutcome::RejectedMismatch; }
    ConfirmOutcome::Confirmed
}

/// Hardened Pajamas destructive confirmation modal routed via `GlModal` (`window.open_alert_dialog`).
pub struct DestructiveConfirmModal { spec: DestructiveConfirmSpec, guard: ConfirmContextGuard, on_confirm: ConfirmExecCb }

impl DestructiveConfirmModal {
    pub fn new(spec: DestructiveConfirmSpec, guard: impl Fn(&App) -> bool + 'static, on_confirm: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self { spec, guard: Rc::new(guard), on_confirm: Rc::new(on_confirm) }
    }

    /// Open via `window.open_alert_dialog`; cancels cleanly on `window.close_all_dialogs(cx)`.
    pub fn open(self, window: &mut Window, cx: &mut App) {
        let input_entity: Option<Entity<InputState>> = match &self.spec.tier {
            DestructiveConfirmTier::Standard => None,
            DestructiveConfirmTier::TypedName { expected } => {
                let ph = format!("Type `{expected}` to confirm");
                Some(cx.new(|cx| InputState::new(window, cx).placeholder(ph)))
            }
        };
        let spec_body = self.spec.clone();
        let spec_ok = self.spec.clone();
        let input_body = input_entity.clone();
        let input_ok = input_entity;
        let guard = self.guard;
        let exec = self.on_confirm;

        GlModal::new(self.spec.title)
            .size(GlModalSize::Md)
            .variant(GlModalVariant::Confirm)
            .dismissible(true)
            .cancel_label("Cancel")
            .body(move |_w, cx| {
                let t = cx.pajamas();
                let mut col = div().flex().flex_col().gap(px(SpacingScale::S3))
                    .child(
                        div().p(px(SpacingScale::S3)).rounded(BorderRadius::Md.px())
                            .bg(t.bg_subtle.hsla()).border_1().border_color(t.border_subtle.hsla())
                            .flex().flex_col().gap(px(4.0)).text_size(TypeScale::S200.px())
                            .child(format!("Host: {}", spec_body.host))
                            .child(format!("Project: {}", spec_body.project))
                            .child(format!("Target: {}", spec_body.target)),
                    );
                if let Some(detail) = &spec_body.detail {
                    col = col.child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(detail.clone()));
                }
                if let (DestructiveConfirmTier::TypedName { expected }, Some(ent)) = (&spec_body.tier, &input_body) {
                    col = col.child(
                        div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight())
                            .text_color(t.text_danger.hsla())
                            .child(format!("Enter `{expected}` to confirm this destructive action:")),
                    )
                    .child(Input::new(ent));
                }
                col.into_any_element()
            })
            .primary_action(self.spec.action_label, GlButtonVariant::Danger, move |_, w, cx| {
                let typed = input_ok.as_ref().map(|e| e.read(cx).value().to_string()).unwrap_or_default();
                let guard_ok = guard(cx);
                match evaluate_guarded_confirm(&spec_ok, &typed, &|| guard_ok) {
                    ConfirmOutcome::Confirmed => { exec(w, cx); true }
                    ConfirmOutcome::AbortedStaleContext => { w.close_all_dialogs(cx); true }
                    ConfirmOutcome::RejectedMismatch => false,
                }
            })
            .open(window, cx);
    }
}

/// Saving and feedback bar state (`design.gitlab.com/patterns/saving-and-feedback`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SaveFeedbackState { #[default] Idle, Saving, Saved(SharedString), Error(SharedString) }

type RetryCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Inline Pajamas saving & feedback status strip with retry action.
pub struct SaveFeedbackBar { id: ElementId, state: SaveFeedbackState, on_retry: Option<RetryCb> }

impl SaveFeedbackBar {
    pub fn new(id: impl Into<ElementId>, state: SaveFeedbackState) -> Self { Self { id: id.into(), state, on_retry: None } }
    pub fn on_retry(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_retry = Some(Rc::new(f)); self }
    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        match self.state {
            SaveFeedbackState::Idle => div().into_any_element(),
            SaveFeedbackState::Saving => div().flex().items_center().gap(px(SpacingScale::S2)).text_size(TypeScale::S200.px())
                .text_color(t.text_subtle.hsla()).child(GlLoadingIcon::new(self.id).size(GlLoadingSize::Sm).render(cx))
                .child("Saving changes…").into_any_element(),
            SaveFeedbackState::Saved(msg) => div().flex().items_center().gap(px(SpacingScale::S2)).text_size(TypeScale::S200.px())
                .text_color(t.text_success.hsla())
                .child(GlIcon::new("check-circle-filled").size(GlIconSize::Px14).color(t.status_success_icon.hsla()).build(cx))
                .child(msg).into_any_element(),
            SaveFeedbackState::Error(msg) => {
                let mut alert = GlAlert::new(self.id, msg).variant(GlAlertVariant::Danger).dismissible(false);
                if let Some(cb) = self.on_retry {
                    alert = alert.primary_action("Retry", move |ev, w, cx| cb(ev, w, cx));
                }
                alert.render(window, cx)
            }
        }
    }
}

/// Pajamas loading orchestration threshold (`300ms` delay avoids spinner flash; `200ms` fade).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadingPhase { PendingSilent, LoadingIndicator, ContentReady }
pub struct LoadingOrchestrator;
impl LoadingOrchestrator {
    pub const DELAY_THRESHOLD_MS: u64 = 300;
    pub const FADE_DURATION_MS: u64 = 200;
    pub const fn resolve_phase(is_loading: bool, elapsed_ms: u64) -> LoadingPhase {
        if !is_loading { return LoadingPhase::ContentReady; }
        if elapsed_ms < Self::DELAY_THRESHOLD_MS { LoadingPhase::PendingSilent } else { LoadingPhase::LoadingIndicator }
    }
}
