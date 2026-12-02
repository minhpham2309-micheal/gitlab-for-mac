use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui_kit::{
    component::{
        input::{InputEvent, InputState},
        resizable::{h_resizable, resizable_panel, v_resizable},
    },
    px, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Subscription,
    Task, UniformListScrollHandle, Window,
};

use crate::gitlab::log_model::{LogModel, LogSearchHit, VisibleLogRow};
use crate::gitlab::realtime::{RealtimeTopic, SubscriptionLease};
use crate::gitlab::{
    job_is_live, pipeline_is_live, BridgeJob, Job, Pipeline, PipelineDetail, PipelineDetailTab,
    PipelineScope, PipelineTestSummary,
};
use crate::nav::Screen;

use super::super::state::{AppEvent, AppState, TabId};
use super::job_log::render_job_log;
use super::pipeline_graph::render_stage_graph;
use super::pipelines_detail::render_pipeline_detail_view;
use super::pipelines_list::render_pipelines_list;
use super::pipelines_table::render_pipelines_table_view;

pub struct PipelinesView {
    pub(crate) state: Entity<AppState>,
    pub(crate) tab_id: TabId,
    pub(crate) visible: bool,
    pub(crate) split_mode: bool,
    pub(crate) scope: PipelineScope,
    pub(crate) detail_tab: PipelineDetailTab,
    pub(crate) pipe_filter_input: Entity<InputState>,
    pub(crate) pipelines: Vec<Pipeline>,
    pub(crate) selected_pipeline: Option<Pipeline>,
    pub(crate) selected_detail: Option<PipelineDetail>,
    pub(crate) selected_test_summary: Option<PipelineTestSummary>,
    pub(crate) selected_stage_ids: Vec<u64>,
    pub(crate) stages_cache: HashMap<u64, Vec<&'static str>>,
    pub(crate) pending_pipeline_id: Option<u64>,
    pub(crate) jobs: Vec<Job>,
    pub(crate) bridges: Vec<BridgeJob>,
    pub(crate) selected_job: Option<Job>,
    pub(crate) branches: Vec<String>,
    pub(crate) log_model: LogModel,
    pub(crate) visible_rows: Vec<VisibleLogRow>,
    pub(crate) log_offset: u64,
    pub(crate) auto_scroll_tail: bool,
    pub(crate) wrap_lines: bool,
    pub(crate) graph_zoom_pct: u16,
    pub(crate) log_scroll: UniformListScrollHandle,
    pub(crate) search_input: Entity<InputState>,
    pub(crate) search_hits: Vec<LogSearchHit>,
    pub(crate) search_idx: usize,
    pub(crate) sel_anchor: Option<usize>,
    pub(crate) sel_end: Option<usize>,
    pub(crate) load_task: Option<Task<()>>,
    pub(crate) jobs_task: Option<Task<()>>,
    pub(crate) ci_poll_task: Option<Task<()>>,
    pub(crate) trace_poll_task: Option<Task<()>>,
    pub(crate) search_debounce_task: Option<Task<()>>,
    pub(crate) action_task: Option<Task<()>>,
    pub(crate) download_task: Option<Task<()>>,
    pub(crate) branches_task: Option<Task<()>>,
    pub(crate) rt_leases: HashMap<RealtimeTopic, SubscriptionLease>,
    pub(crate) rt_task: Option<Task<()>>,
    pub(crate) rt_debounce_task: Option<Task<()>>,
    pub(crate) rt_refresh_in_flight: bool,
    pub(crate) rt_refresh_dirty: bool,
    pub(crate) rt_last_resync: Option<Instant>,
    pub(crate) ci_poll_interval: Option<Duration>,
    pub(crate) list_dirty: bool,
    pub(crate) last_loaded_at: Option<Instant>,
    _subs: Vec<Subscription>,
}

impl PipelinesView {
    pub fn new(state: Entity<AppState>, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Find in log… (⌘F)"));
        let pipe_filter_input = cx.new(|cx| InputState::new(window, cx).placeholder("Filter pipelines by #ID, ref, SHA, status, source…"));
        let sub_filter = cx.subscribe_in(&pipe_filter_input, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) { cx.notify(); }
        });
        let sub_search = cx.subscribe_in(&search_input, window, |this, _, ev: &InputEvent, _, cx| {
            match ev {
                InputEvent::Change => this.schedule_search(cx),
                InputEvent::PressEnter { shift, .. } => this.jump_search(!*shift, cx),
                _ => {}
            }
        });
        let sub_state = cx.subscribe_in(&state, window, |this, _, ev: &AppEvent, w, cx| {
            this.handle_app_event(ev, w, cx);
        });
        let (initial_visible, initial_wrap, initial_zoom) = {
            let st = state.read(cx);
            (
                st.is_tab_screen_active(tab_id, Screen::Pipelines),
                st.prefs.default_log_wrap,
                st.prefs.pipeline_graph_zoom(),
            )
        };
        cx.defer_in(window, |view, window, cx| view.bootstrap_on_mount(window, cx));
        Self {
            state, tab_id, visible: initial_visible, split_mode: false, scope: PipelineScope::All,
            detail_tab: PipelineDetailTab::Pipeline, pipe_filter_input,
            pipelines: Vec::new(), selected_pipeline: None, selected_detail: None,
            selected_test_summary: None, selected_stage_ids: Vec::new(), stages_cache: HashMap::new(), pending_pipeline_id: None,
            jobs: Vec::new(), bridges: Vec::new(), selected_job: None, branches: Vec::new(),
            log_model: LogModel::new(), visible_rows: Vec::new(), log_offset: 0,
            auto_scroll_tail: true, wrap_lines: initial_wrap, graph_zoom_pct: initial_zoom,
            log_scroll: UniformListScrollHandle::new(),
            search_input, search_hits: Vec::new(), search_idx: 0, sel_anchor: None, sel_end: None,
            load_task: None, jobs_task: None, ci_poll_task: None, trace_poll_task: None,
            search_debounce_task: None, action_task: None, download_task: None,
            branches_task: None, rt_leases: HashMap::new(), rt_task: None,
            rt_debounce_task: None, rt_refresh_in_flight: false, rt_refresh_dirty: false,
            rt_last_resync: None, ci_poll_interval: None, list_dirty: false, last_loaded_at: None,
            _subs: vec![sub_filter, sub_search, sub_state],
        }
    }

    pub fn is_split_mode(&self) -> bool { self.split_mode }
    pub fn is_visible(&self) -> bool { self.visible }
    pub fn selected_job_status(&self) -> Option<&str> { self.selected_job.as_ref().map(|j| j.status.as_str()) }
    pub fn jobs_count(&self) -> usize { self.jobs.len() }
    pub fn toggle_split_mode(&mut self, cx: &mut Context<Self>) { self.split_mode = !self.split_mode; cx.notify(); }
    pub fn back_to_list(&mut self, cx: &mut Context<Self>) {
        (self.selected_pipeline, self.selected_detail, self.selected_test_summary) = (None, None, None);
        self.selected_stage_ids.clear();
        self.close_job_log(cx);
    }
    pub fn close_job_log(&mut self, cx: &mut Context<Self>) {
        (self.selected_job, self.trace_poll_task) = (None, None);
        self.wipe_log();
        self.sync_summary(cx);
        self.sync_realtime_leases(cx);
        cx.notify();
    }

    pub(crate) fn sync_summary(&self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let job = self.selected_job.clone();
        let pipe = self.selected_pipeline.clone();
        let following = self.auto_scroll_tail && job.as_ref().is_some_and(|j| job_is_live(&j.status));
        self.state.update(cx, |s, _| {
            let Some(tab) = s.tab_mut(tab_id) else { return; };
            tab.summary.has_active_job = job.is_some();
            tab.summary.active_job_id = job.as_ref().map(|j| j.id);
            tab.summary.active_job_manual = job.as_ref().is_some_and(|j| j.status == "manual");
            tab.summary.active_pipeline_id = pipe.as_ref().map(|p| p.id);
            tab.summary.active_pipeline_live = pipe.as_ref().is_some_and(|p| pipeline_is_live(&p.status));
            tab.summary.following_log = following;
            tab.summary.active_job_label = job.as_ref().map(|j| format!("{} (#{})", j.name, j.id));
            tab.summary.active_pipeline_label = pipe.as_ref().map(|p| format!("#{} ({})", p.id, p.git_ref));
            if let Some(j) = &job {
                tab.summary.active_web_url = Some(j.web_url.clone());
            } else if let Some(p) = &pipe {
                tab.summary.active_web_url = Some(p.web_url.clone());
            }
        });
    }
}

impl Render for PipelinesView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_ci = self.state.read(cx).tab(self.tab_id).is_some_and(|t| t.project_permissions.can_run_pipelines());
        if !self.split_mode {
            return if let Some(pipe) = self.selected_pipeline.clone() {
                render_pipeline_detail_view(self, &pipe, can_ci, cx).into_any_element()
            } else {
                render_pipelines_table_view(self, can_ci, cx).into_any_element()
            };
        }
        let left = render_pipelines_list(self.pipelines.clone(), self.selected_pipeline.as_ref(), can_ci, cx);
        let graph = render_stage_graph(
            &self.jobs, &self.bridges, self.selected_job.as_ref().map(|j| j.id),
            self.graph_zoom_pct, can_ci, cx,
        );
        let log_view = render_job_log(self, cx);
        let right = v_resizable("pipelines-right-split")
            .child(resizable_panel().size(px(270.)).size_range(px(140.)..px(520.)).child(graph))
            .child(resizable_panel().child(log_view));
        h_resizable("pipelines-main-split")
            .child(resizable_panel().size(px(290.)).size_range(px(220.)..px(460.)).child(left))
            .child(resizable_panel().child(right))
            .into_any_element()
    }
}
