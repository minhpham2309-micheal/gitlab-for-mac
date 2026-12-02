use std::time::Duration;

use gpui_kit::Context;

use crate::gitlab::realtime::{RealtimeHub, RealtimeTopic};
use crate::gitlab::{
    job_is_live, pipeline_is_live, BridgeJob, GitLab, Job, Pipeline, PipelineDetail,
    PipelineTestSummary,
};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::pipelines::PipelinesView;
use super::pipelines_poll::summarize_stage_statuses;
use super::pipelines_realtime::MAX_LIVE_JOB_LEASES;

const RT_DEBOUNCE_MS: u64 = 350;

type PollDetailBundle = (Vec<Job>, Vec<BridgeJob>, Option<PipelineDetail>, Option<PipelineTestSummary>);

impl PipelinesView {
    pub(crate) fn compute_ci_poll_interval(
        &self,
        project_id: u64,
        hub: Option<&RealtimeHub>,
    ) -> Option<Duration> {
        let has_live_pipe = self.pipelines.iter().any(|p| pipeline_is_live(&p.status));
        let selected_live = self.selected_pipeline.as_ref().is_some_and(|p| pipeline_is_live(&p.status));
        let tier1_live = hub.is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiPipelineStatuses { project_id }));
        if tier1_live {
            if !has_live_pipe { return None; }
            if selected_live {
                let live_jobs: Vec<u64> = self.jobs.iter().filter(|j| job_is_live(&j.status)).map(|j| j.id).collect();
                let all_covered = live_jobs.len() <= MAX_LIVE_JOB_LEASES
                    && hub.is_some_and(|h| live_jobs.iter().all(|&id| h.is_topic_live(&RealtimeTopic::CiJobStatus { job_id: id })));
                if !all_covered { return Some(Duration::from_secs(5)); }
            }
            return Some(Duration::from_secs(60));
        }

        let tier2_live = self.selected_pipeline.as_ref().is_some_and(|p| {
            hub.is_some_and(|h| h.is_topic_live(&RealtimeTopic::CiPipelineStatus { pipeline_id: p.id }))
        });
        if tier2_live {
            return Some(Duration::from_secs(if has_live_pipe { 15 } else { 30 }));
        }
        Some(Duration::from_secs(if has_live_pipe { 3 } else { 30 }))
    }

    pub(crate) fn schedule_rt_refresh(&mut self, cx: &mut Context<Self>) {
        self.rt_refresh_dirty = true;
        if self.rt_refresh_in_flight || self.rt_debounce_task.is_some() { return; }
        self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(RT_DEBOUNCE_MS)).await;
            let _ = this.update(cx, |v, cx| {
                v.rt_debounce_task = None;
                v.flush_rt_refresh(cx);
            });
        }));
    }

    fn flush_rt_refresh(&mut self, cx: &mut Context<Self>) {
        if !self.rt_refresh_dirty || self.rt_refresh_in_flight || !self.visible { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode || !st.is_tab_screen_active(tab_id, Screen::Pipelines) {
            self.rt_refresh_dirty = false;
            return;
        }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let pid = self.selected_pipeline.as_ref().map(|p| p.id);
        (self.rt_refresh_dirty, self.rt_refresh_in_flight) = (false, true);

        self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move { fetch_ci_snapshot(&client, project.id, pid).await }).await;
            let _ = this.update(cx, |v, cx| {
                (v.rt_debounce_task, v.rt_refresh_in_flight) = (None, false);
                let cur = v.state.read(cx);
                if !v.visible
                    || !cur.is_tab_screen_active(tab_id, Screen::Pipelines)
                    || cur.host_epoch != h_ep
                    || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep)
                {
                    return;
                }
                if let Ok(Some((pipes, bundle))) = res {
                    v.apply_ci_snapshot(pid, pipes, bundle, cx);
                }
                if v.rt_refresh_dirty { v.schedule_rt_refresh(cx); }
            });
        }));
    }

    pub(crate) fn ensure_ci_poll(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let (desired, client, project, h_ep, p_ep) = {
            let st = self.state.read(cx);
            if !self.visible || st.offline_mode || !st.is_tab_screen_active(tab_id, Screen::Pipelines) {
                (self.ci_poll_task, self.ci_poll_interval) = (None, None);
                return;
            }
            let Some(tab) = st.tab(tab_id) else { return; };
            let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
            (self.compute_ci_poll_interval(project.id, st.realtime.as_ref()), client, project, st.host_epoch, tab.project_epoch)
        };
        let Some(interval) = desired else {
            (self.ci_poll_task, self.ci_poll_interval) = (None, None);
            return;
        };
        if self.ci_poll_task.is_some() && self.ci_poll_interval == Some(interval) { return; }
        self.ci_poll_interval = Some(interval);
        self.ci_poll_task = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(interval).await;
            let Ok(Some(pid)) = this.read_with(cx, |v, cx| {
                let cur = v.state.read(cx);
                (v.visible && cur.is_tab_screen_active(tab_id, Screen::Pipelines))
                    .then(|| v.selected_pipeline.as_ref().map(|p| p.id))
            }) else {
                let _ = this.update(cx, |v, _| { (v.ci_poll_task, v.ci_poll_interval) = (None, None); });
                break;
            };
            let c = client.clone();
            let res = spawn_tokio(async move { fetch_ci_snapshot(&c, project.id, pid).await }).await;
            let keep = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if !v.visible || !cur.is_tab_screen_active(tab_id, Screen::Pipelines)
                    || cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep)
                {
                    (v.ci_poll_task, v.ci_poll_interval) = (None, None);
                    return false;
                }
                if let Ok(Some((pipes, bundle))) = res { v.apply_ci_snapshot(pid, pipes, bundle, cx); }
                true
            });
            if !matches!(keep, Ok(true)) { break; }
        }));
    }

    fn apply_ci_snapshot(
        &mut self,
        pid: Option<u64>,
        pipes: Vec<Pipeline>,
        bundle: Option<PollDetailBundle>,
        cx: &mut Context<Self>,
    ) {
        let tab_id = self.tab_id;
        let live = pipes.iter().filter(|p| pipeline_is_live(&p.status)).count();
        self.pipelines = pipes;
        self.state.update(cx, |s, _| {
            if let Some(t) = s.tab_mut(tab_id) { t.counts.live_pipelines = live; }
        });
        if let Some(sel_pid) = self.selected_pipeline.as_ref().map(|p| p.id)
            && let Some(fresh) = self.pipelines.iter().find(|p| p.id == sel_pid).cloned()
        {
            self.selected_pipeline = Some(fresh);
        }
        if self.selected_pipeline.as_ref().map(|p| p.id) == pid
            && let Some((jobs, bridges, detail, tests)) = bundle
        {
            if let Some(id) = pid { self.stages_cache.insert(id, summarize_stage_statuses(&jobs, &bridges)); }
            let was_live = self.selected_job.as_ref().is_some_and(|j| job_is_live(&j.status));
            (self.jobs, self.bridges) = (jobs, bridges);
            if detail.is_some() { self.selected_detail = detail; }
            if tests.is_some() { self.selected_test_summary = tests; }
            if let Some(sel_id) = self.selected_job.as_ref().map(|j| j.id)
                && let Some(updated) = self.jobs.iter().find(|j| j.id == sel_id).cloned()
            {
                let now_live = job_is_live(&updated.status);
                self.selected_job = Some(updated);
                if was_live && !now_live { self.start_trace_stream(false, cx); }
            }
        }
        self.sync_summary(cx);
        self.sync_realtime_leases(cx);
        cx.notify();
    }
}

async fn fetch_ci_snapshot(
    client: &GitLab,
    project_id: u64,
    pid: Option<u64>,
) -> Option<(Vec<Pipeline>, Option<PollDetailBundle>)> {
    let pipes = client.pipelines(project_id).await.ok()?;
    let bundle = match pid {
        Some(id) => {
            let (j, b, d, t) = tokio::join!(
                client.pipeline_jobs_all(project_id, id),
                client.pipeline_bridges(project_id, id),
                client.pipeline_detail(project_id, id),
                client.pipeline_test_report_summary(project_id, id),
            );
            j.ok().map(|jobs| (jobs, b.unwrap_or_default(), d.ok(), t.ok().flatten()))
        }
        None => None,
    };
    Some((pipes, bundle))
}
