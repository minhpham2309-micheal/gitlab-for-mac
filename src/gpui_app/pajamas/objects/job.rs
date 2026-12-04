//! Pajamas Job Object (`GlJobRow`, `GlJobObjectCard`, status/duration/coverage/actions).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{
    GlAlert, GlAlertVariant, GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize,
};
use crate::gpui_app::pajamas::content::format_duration;
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Canonical GitLab CI Job status mapped to Pajamas status badges & icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlJobStatus { #[default] Created, Pending, Running, Success, Failed, Canceled, Skipped, Manual, Warning }

impl GlJobStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Created => "Created", Self::Pending => "Pending", Self::Running => "Running",
            Self::Success => "Passed", Self::Failed => "Failed", Self::Canceled => "Canceled",
            Self::Skipped => "Skipped", Self::Manual => "Manual", Self::Warning => "Passed with warnings",
        }
    }
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Created => "status_created", Self::Pending => "status_pending",
            Self::Running => "status_running", Self::Success => "status_success",
            Self::Failed => "status_failed", Self::Canceled => "status_canceled",
            Self::Skipped => "status_skipped", Self::Manual => "status_manual",
            Self::Warning => "status_warning",
        }
    }
    pub const fn badge_variant(self) -> GlBadgeVariant {
        match self {
            Self::Success => GlBadgeVariant::Success,
            Self::Failed => GlBadgeVariant::Danger,
            Self::Running => GlBadgeVariant::Info,
            Self::Warning => GlBadgeVariant::Warning,
            _ => GlBadgeVariant::Neutral,
        }
    }
}

/// Offline/UI data model for [`GlJobRow`] and [`GlJobObjectCard`].
#[derive(Debug, Clone)]
pub struct GlJobSpec {
    pub id: u64,
    pub name: SharedString,
    pub stage: SharedString,
    pub status: GlJobStatus,
    pub duration_secs: Option<u64>,
    pub coverage_pct: Option<f32>,
    pub failure_reason: Option<SharedString>,
    pub can_retry: bool,
    pub can_cancel: bool,
    pub can_play: bool,
    pub has_artifacts: bool,
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Default)]
pub struct JobActions {
    pub on_retry: Option<ClickCb>,
    pub on_cancel: Option<ClickCb>,
    pub on_play: Option<ClickCb>,
    pub on_download: Option<ClickCb>,
}

fn render_status_pill(id: ElementId, status: GlJobStatus, cx: &App) -> AnyElement {
    if status == GlJobStatus::Running {
        return div().flex().items_center().gap(px(4.0))
            .child(GlLoadingIcon::new(ElementId::NamedChild(id.clone().into(), "spin".into())).size(GlLoadingSize::Sm).render(cx))
            .child(GlBadge::new(id).label(status.label()).variant(status.badge_variant()).render(cx))
            .into_any_element();
    }
    GlBadge::new(id).label(status.label()).icon(status.icon_name()).variant(status.badge_variant()).render(cx)
}

fn render_action_buttons(base: &ElementId, spec: &GlJobSpec, acts: JobActions, cx: &App) -> AnyElement {
    let mut row = div().flex().items_center().gap(px(4.0));
    if spec.can_play {
        let mut b = GlButton::new(ElementId::NamedChild(base.clone().into(), "play".into())).icon("play").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
        if let Some(cb) = acts.on_play { b = b.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        row = row.child(b.render(cx));
    }
    if spec.can_retry {
        let mut b = GlButton::new(ElementId::NamedChild(base.clone().into(), "rty".into())).icon("retry").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
        if let Some(cb) = acts.on_retry { b = b.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        row = row.child(b.render(cx));
    }
    if spec.can_cancel {
        let mut b = GlButton::new(ElementId::NamedChild(base.clone().into(), "can".into())).icon("cancel").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
        if let Some(cb) = acts.on_cancel { b = b.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        row = row.child(b.render(cx));
    }
    if spec.has_artifacts {
        let mut b = GlButton::new(ElementId::NamedChild(base.clone().into(), "art".into())).icon("download").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
        if let Some(cb) = acts.on_download { b = b.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        row = row.child(b.render(cx));
    }
    row.into_any_element()
}

/// Compact horizontal Pajamas Job row for job lists & stage tables.
pub struct GlJobRow { id: ElementId, spec: GlJobSpec, actions: JobActions }

impl GlJobRow {
    pub fn new(id: impl Into<ElementId>, spec: GlJobSpec) -> Self { Self { id: id.into(), spec, actions: JobActions::default() } }
    pub fn actions(mut self, actions: JobActions) -> Self { self.actions = actions; self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut row = div().id(self.id.clone()).w_full().px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
            .rounded(BorderRadius::Md.px()).border_1().border_color(t.border_subtle.hsla()).bg(t.bg_default.hsla())
            .flex().items_center().justify_between().gap(px(SpacingScale::S3))
            .child(
                div().flex().items_center().gap(px(SpacingScale::S2)).flex_1().min_w_0()
                    .child(render_status_pill(ElementId::NamedChild(self.id.clone().into(), "st".into()), self.spec.status, cx))
                    .child(div().font_family("GitLab Mono").text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(format!("#{}", self.spec.id)))
                    .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_default.hsla()).truncate().child(self.spec.name.clone()))
                    .child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), "stg".into())).label(self.spec.stage.clone()).variant(GlBadgeVariant::Neutral).render(cx)),
            );
        let mut meta = div().flex().items_center().gap(px(SpacingScale::S2));
        if let Some(secs) = self.spec.duration_secs {
            meta = meta.child(div().flex().items_center().gap(px(4.0)).text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla())
                .child(GlIcon::new("timer").size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx))
                .child(format_duration(secs)));
        }
        if let Some(cov) = self.spec.coverage_pct {
            meta = meta.child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), "cov".into())).label(format!("{cov:.1}%")).variant(GlBadgeVariant::Info).render(cx));
        }
        meta = meta.child(render_action_buttons(&self.id, &self.spec, self.actions, cx));
        row = row.child(meta);
        row.into_any_element()
    }
}

/// Full Pajamas Job Object card with failure callout & action toolbar.
pub struct GlJobObjectCard { id: ElementId, spec: GlJobSpec, actions: JobActions }

impl GlJobObjectCard {
    pub fn new(id: impl Into<ElementId>, spec: GlJobSpec) -> Self { Self { id: id.into(), spec, actions: JobActions::default() } }
    pub fn actions(mut self, actions: JobActions) -> Self { self.actions = actions; self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let mut card = div().id(self.id.clone()).w_full().p(px(SpacingScale::S4)).rounded(BorderRadius::Lg.px())
            .border_1().border_color(t.border_default.hsla()).bg(t.bg_default.hsla()).flex().flex_col().gap(px(SpacingScale::S3))
            .child(div().flex().items_center().justify_between().gap(px(SpacingScale::S3))
                .child(div().flex().items_center().gap(px(SpacingScale::S2))
                    .child(render_status_pill(ElementId::NamedChild(self.id.clone().into(), "st".into()), self.spec.status, cx))
                    .child(div().text_size(TypeScale::S400.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(format!("Job #{} · {}", self.spec.id, self.spec.name))))
                .child(render_action_buttons(&self.id, &self.spec, self.actions, cx)))
            .child(div().flex().items_center().gap(px(SpacingScale::S3)).text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla())
                .child(format!("Stage: {}", self.spec.stage))
                .children(self.spec.duration_secs.map(|s| format!("Duration: {}", format_duration(s))))
                .children(self.spec.coverage_pct.map(|c| format!("Coverage: {c:.1}%"))));

        if let Some(reason) = self.spec.failure_reason {
            card = card.child(
                GlAlert::new(ElementId::NamedChild(self.id.into(), "fail".into()), reason)
                    .variant(GlAlertVariant::Danger).dismissible(false).render(window, cx),
            );
        }
        card.into_any_element()
    }
}
