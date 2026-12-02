use std::collections::HashSet;
use std::time::{Duration, Instant};

use gpui_kit::Context;
use tokio::sync::broadcast::error::RecvError;

use crate::gitlab::realtime::{RealtimeEvent, RealtimeTopic};
use crate::gitlab::{job_is_live, pipeline_is_live};
use crate::nav::Screen;

use super::pipelines::PipelinesView;

pub(crate) const MAX_LIVE_JOB_LEASES: usize = 12;
const MAX_LIVE_STAGE_LEASES: usize = 10;
const RECONNECT_RESYNC_COOLDOWN: Duration = Duration::from_secs(2);

impl PipelinesView {
    pub fn active_realtime_lease_count(&self) -> usize {
        self.rt_leases.len()
    }

    pub(crate) fn stop_realtime(&mut self) {
        self.rt_leases.clear();
        (self.rt_task, self.rt_debounce_task) = (None, None);
        (self.rt_refresh_in_flight, self.rt_refresh_dirty) = (false, false);
        (self.ci_poll_task, self.ci_poll_interval) = (None, None);
    }

    pub(crate) fn sync_realtime_leases(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let (active, project_id, has_hub) = {
            let st = self.state.read(cx);
            let act = self.visible && st.is_tab_screen_active(tab_id, Screen::Pipelines);
            let pid = st.tab(tab_id).and_then(|t| t.project.as_ref().map(|p| p.id));
            (act, pid, st.realtime.is_some())
        };
        if !active || project_id.is_none() {
            self.stop_realtime();
            return;
        }
        let project_id = project_id.unwrap();
        if !has_hub {
            self.rt_leases.clear();
            (self.rt_task, self.rt_debounce_task) = (None, None);
            (self.rt_refresh_in_flight, self.rt_refresh_dirty) = (false, false);
            self.ensure_ci_poll(cx);
            return;
        }

        // Subscribe to hub events BEFORE sending HubCmd::Subscribe so early events aren't missed.
        self.ensure_rt_listener(cx);
        let mut desired = HashSet::new();
        desired.insert(RealtimeTopic::CiPipelineStatuses { project_id });
        if let Some(pipe) = &self.selected_pipeline {
            desired.insert(RealtimeTopic::CiPipelineStatus { pipeline_id: pipe.id });
            if pipeline_is_live(&pipe.status) {
                for job in self.jobs.iter().filter(|j| job_is_live(&j.status)).take(MAX_LIVE_JOB_LEASES) {
                    desired.insert(RealtimeTopic::CiJobStatus { job_id: job.id });
                }
                for &stage_id in self.selected_stage_ids.iter().take(MAX_LIVE_STAGE_LEASES) {
                    desired.insert(RealtimeTopic::CiStageUpdated { stage_id });
                    desired.insert(RealtimeTopic::CiStageStatus { stage_id });
                }
            }
        }
        if let Some(job) = &self.selected_job && job_is_live(&job.status) {
            desired.insert(RealtimeTopic::CiJobStatus { job_id: job.id });
        }

        // Insert newly desired topics first so shared project leases never dip 1 -> 0.
        {
            let st = self.state.read(cx);
            if let Some(hub) = st.realtime.as_ref() {
                for topic in &desired {
                    if !self.rt_leases.contains_key(topic) {
                        self.rt_leases.insert(topic.clone(), hub.subscribe(topic.clone()));
                    }
                }
            }
        }
        self.rt_leases.retain(|topic, _| desired.contains(topic));
        self.ensure_ci_poll(cx);
    }

    fn ensure_rt_listener(&mut self, cx: &mut Context<Self>) {
        if self.rt_task.is_some() { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let (Some(hub), Some(tab)) = (st.realtime.as_ref(), st.tab(tab_id)) else { return; };
        let Some(project_id) = tab.project.as_ref().map(|p| p.id) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let mut rx = hub.events();
        self.rt_task = Some(cx.spawn(async move |this, cx| loop {
            match rx.recv().await {
                Ok(ev) => if !matches!(this.update(cx, |v, cx| v.handle_realtime_event(ev, h_ep, p_ep, project_id, cx)), Ok(true)) { break; },
                Err(RecvError::Lagged(_)) => if !matches!(this.update(cx, |v, cx| v.handle_realtime_lagged(h_ep, p_ep, cx)), Ok(true)) { break; },
                Err(RecvError::Closed) => {
                    let _ = this.update(cx, |v, _| v.rt_task = None);
                    break;
                }
            }
        }));
    }

    fn handle_realtime_lagged(&mut self, h_ep: u64, p_ep: u64, cx: &mut Context<Self>) -> bool {
        if !self.is_rt_ctx_valid(h_ep, p_ep, cx) {
            self.rt_task = None;
            return false;
        }
        self.sync_realtime_leases(cx);
        self.schedule_rt_refresh(cx);
        true
    }

    fn is_rt_ctx_valid(&self, h_ep: u64, p_ep: u64, cx: &Context<Self>) -> bool {
        let cur = self.state.read(cx);
        self.visible
            && cur.host_epoch == h_ep
            && cur.is_tab_screen_active(self.tab_id, Screen::Pipelines)
            && cur.tab(self.tab_id).is_some_and(|t| t.project_epoch == p_ep)
    }

    fn handle_realtime_event(
        &mut self,
        ev: RealtimeEvent,
        h_ep: u64,
        p_ep: u64,
        project_id: u64,
        cx: &mut Context<Self>,
    ) -> bool {
        if ev.host_epoch() != h_ep || !self.is_rt_ctx_valid(h_ep, p_ep, cx) {
            self.rt_task = None;
            return false;
        }
        match ev {
            RealtimeEvent::PipelineUpdated { project_id: ev_pid, pipeline_id, status, .. } => {
                let relevant = ev_pid == Some(project_id)
                    || self.pipelines.iter().any(|p| p.id == pipeline_id)
                    || self.selected_pipeline.as_ref().is_some_and(|p| p.id == pipeline_id);
                if relevant {
                    if let Some(p) = self.pipelines.iter_mut().find(|p| p.id == pipeline_id) {
                        p.status = status.clone();
                    }
                    if let Some(sel) = self.selected_pipeline.as_mut().filter(|p| p.id == pipeline_id) {
                        sel.status = status;
                    }
                    let live = self.pipelines.iter().filter(|p| pipeline_is_live(&p.status)).count();
                    let tab_id = self.tab_id;
                    self.state.update(cx, |s, _| {
                        if let Some(t) = s.tab_mut(tab_id) { t.counts.live_pipelines = live; }
                    });
                    self.sync_summary(cx);
                    self.sync_realtime_leases(cx);
                    self.schedule_rt_refresh(cx);
                    cx.notify();
                }
            }
            RealtimeEvent::JobStatusUpdated { job_id, status, .. } => {
                let mut touched = false;
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.status = status.clone();
                    touched = true;
                }
                if let Some(sel) = self.selected_job.as_mut().filter(|j| j.id == job_id) {
                    let was_live = job_is_live(&sel.status);
                    sel.status = status.clone();
                    touched = true;
                    if was_live && !job_is_live(&status) {
                        self.start_trace_stream(false, cx);
                        self.sync_summary(cx);
                        self.sync_realtime_leases(cx);
                    }
                }
                if touched {
                    self.schedule_rt_refresh(cx);
                    cx.notify();
                }
            }
            RealtimeEvent::CiStageUpdated { stage_id, .. } if self.selected_stage_ids.contains(&stage_id) => {
                self.schedule_rt_refresh(cx);
            }
            RealtimeEvent::TopicStateChanged { .. }
            | RealtimeEvent::TransportStateChanged { .. }
            | RealtimeEvent::CapabilityChanged { .. } => self.sync_realtime_leases(cx),
            RealtimeEvent::Reconnected { .. } => {
                let now = Instant::now();
                let ready = self.rt_last_resync.is_none_or(|t| now.saturating_duration_since(t) >= RECONNECT_RESYNC_COOLDOWN);
                self.sync_realtime_leases(cx);
                if ready {
                    self.rt_last_resync = Some(now);
                    self.schedule_rt_refresh(cx);
                }
            }
            _ => {}
        }
        true
    }
}
