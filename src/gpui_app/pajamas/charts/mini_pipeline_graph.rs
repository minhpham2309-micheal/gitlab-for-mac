//! Pajamas `GlMiniPipelineGraph`: stage badges with 1px connectors, job popovers,
//! upstream/downstream linked pipeline triggers, and live animated running status.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ElementId, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{GlButton, GlButtonSize, GlButtonVariant, GlPopover};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::{ActivePajamasTokens as _, PajamasTokens};

type JobActionCb = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type LinkedCb = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// GitLab CI pipeline / stage / job execution status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlPipelineStatus { #[default] Created, Pending, Running, Success, Warning, Failed, Canceled, Skipped, Manual }

impl GlPipelineStatus {
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Success => "status_success_borderless",
            Self::Warning => "status_warning_borderless",
            Self::Failed => "status_failed_borderless",
            Self::Running => "status_running_borderless",
            Self::Pending => "status_pending_borderless",
            Self::Canceled => "status_canceled_borderless",
            Self::Skipped => "status_skipped_borderless",
            Self::Manual => "status_manual_borderless",
            Self::Created => "status_created_borderless",
        }
    }

    pub fn color(self, dark: bool) -> Hsla {
        let t = PajamasTokens::for_mode(dark);
        match self {
            Self::Success => t.status_success_icon.hsla(),
            Self::Warning => t.status_warning_icon.hsla(),
            Self::Failed => t.status_danger_icon.hsla(),
            Self::Running => t.status_info_icon.hsla(),
            Self::Pending => t.status_warning_icon.hsla(),
            Self::Canceled | Self::Skipped | Self::Manual | Self::Created => t.status_neutral_icon.hsla(),
        }
    }
}

/// Single job entry shown inside a stage's dropdown popover.
#[derive(Debug, Clone)]
pub struct GlPipelineJobItem {
    pub id: SharedString,
    pub name: SharedString,
    pub status: GlPipelineStatus,
    pub actionable: bool,
}

/// One stage pill in [`GlMiniPipelineGraph`].
#[derive(Debug, Clone)]
pub struct GlPipelineStage {
    pub name: SharedString,
    pub status: GlPipelineStatus,
    pub jobs: Vec<GlPipelineJobItem>,
}

/// Upstream or downstream linked pipeline pill.
#[derive(Debug, Clone)]
pub struct GlLinkedPipeline {
    pub id: SharedString,
    pub label: SharedString,
    pub status: GlPipelineStatus,
}

/// Pajamas inline mini pipeline graph with clickable stage job popovers & linked pipelines.
pub struct GlMiniPipelineGraph {
    id: ElementId,
    stages: Vec<GlPipelineStage>,
    upstream: Option<GlLinkedPipeline>,
    downstream: Vec<GlLinkedPipeline>,
    on_job_action: Option<JobActionCb>,
    on_linked_click: Option<LinkedCb>,
}

impl GlMiniPipelineGraph {
    pub fn new(id: impl Into<ElementId>, stages: Vec<GlPipelineStage>) -> Self {
        Self { id: id.into(), stages, upstream: None, downstream: Vec::new(), on_job_action: None, on_linked_click: None }
    }
    pub fn upstream(mut self, up: GlLinkedPipeline) -> Self { self.upstream = Some(up); self }
    pub fn downstream(mut self, down: Vec<GlLinkedPipeline>) -> Self { self.downstream = down; self }
    pub fn on_job_action(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_job_action = Some(Rc::new(f)); self
    }
    pub fn on_linked_click(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_linked_click = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let mut row = div().id(self.id.clone()).flex().items_center().gap(px(0.0));

        if let Some(up) = self.upstream {
            row = row.child(render_linked_pill(&self.id, "up", up, &self.on_linked_click, cx))
                .child(GlIcon::new("chevron-right").size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx));
        }

        for (ix, stage) in self.stages.into_iter().enumerate() {
            if ix > 0 { row = row.child(div().w(px(8.0)).h(px(1.0)).bg(t.border_default.hsla())); }
            let col = stage.status.color(dark);
            let sid = ElementId::NamedChild(self.id.clone().into(), format!("st-{ix}").into());
            let badge: AnyElement = if stage.status == GlPipelineStatus::Running {
                div().w(px(22.0)).h(px(22.0)).rounded(BorderRadius::Full.px())
                    .border_1().border_color(col).bg(t.bg_default.hsla())
                    .flex().items_center().justify_center()
                    .child(GlLoadingIcon::new(ElementId::NamedChild(sid.clone().into(), "sp".into())).size(GlLoadingSize::Sm).color(col).render(cx))
                    .into_any_element()
            } else {
                div().w(px(22.0)).h(px(22.0)).rounded(BorderRadius::Full.px())
                    .border_1().border_color(col).bg(t.bg_default.hsla())
                    .flex().items_center().justify_center()
                    .child(GlIcon::new(stage.status.icon_name()).size(GlIconSize::Px12).color(col).build(cx))
                    .into_any_element()
            };

            let jobs = stage.jobs;
            let on_act = self.on_job_action.clone();
            let stage_name = stage.name;
            row = row.child(
                GlPopover::new(sid.clone())
                    .title(format!("Stage: {stage_name}"))
                    .show_close_button(true)
                    .trigger(badge)
                    .content(move |_, _, cx| render_stage_jobs(&sid, &jobs, &on_act, cx))
                    .render(cx),
            );
        }

        for (ix, dn) in self.downstream.into_iter().enumerate() {
            row = row.child(GlIcon::new("chevron-right").size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx))
                .child(render_linked_pill(&self.id, &format!("dn-{ix}"), dn, &self.on_linked_click, cx));
        }
        row.into_any_element()
    }
}

fn render_linked_pill(
    root: &ElementId, suffix: &str, p: GlLinkedPipeline, on_click: &Option<LinkedCb>, cx: &App,
) -> AnyElement {
    let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
    let pid = ElementId::NamedChild(root.clone().into(), suffix.to_string().into());
    let mut el = div()
        .id(pid).px(px(SpacingScale::S2)).py(px(2.0)).rounded(BorderRadius::Full.px())
        .border_1().border_color(t.border_default.hsla()).bg(t.bg_subtle.hsla())
        .flex().items_center().gap(px(SpacingScale::S1)).cursor_pointer()
        .text_size(TypeScale::S100.px()).text_color(t.text_default.hsla())
        .child(GlIcon::new(p.status.icon_name()).size(GlIconSize::Px12).color(p.status.color(dark)).build(cx))
        .child(p.label);
    if let Some(cb) = on_click.clone() { el = el.on_click(move |_, w, cx| cb(&p.id, w, cx)); }
    el.into_any_element()
}

fn render_stage_jobs(root: &ElementId, jobs: &[GlPipelineJobItem], on_act: &Option<JobActionCb>, cx: &App) -> AnyElement {
    let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
    if jobs.is_empty() {
        return div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child("No jobs").into_any_element();
    }
    let mut list = div().flex().flex_col().gap(px(SpacingScale::S1));
    for (ix, job) in jobs.iter().enumerate() {
        let mut row = div().flex().items_center().justify_between().gap(px(SpacingScale::S3))
            .child(div().flex().items_center().gap(px(SpacingScale::S2))
                .child(GlIcon::new(job.status.icon_name()).size(GlIconSize::Px12).color(job.status.color(dark)).build(cx))
                .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Normal.weight())
                    .text_color(t.text_default.hsla()).child(job.name.clone())));
        if job.actionable {
            let icon = match job.status { GlPipelineStatus::Running => "cancel", GlPipelineStatus::Manual => "play", _ => "retry" };
            let jid = job.id.clone();
            let cb = on_act.clone();
            row = row.child(
                GlButton::new(ElementId::NamedChild(root.clone().into(), format!("ja-{ix}").into()))
                    .icon(icon).variant(GlButtonVariant::Default).size(GlButtonSize::Small)
                    .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(&jid, w, cx); })
                    .render(cx),
            );
        }
        list = list.child(row);
    }
    list.into_any_element()
}
