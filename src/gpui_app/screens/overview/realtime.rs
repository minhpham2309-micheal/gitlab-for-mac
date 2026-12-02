use std::collections::HashSet;
use std::time::{Duration, Instant};

use gpui_kit::Context;
use tokio::sync::broadcast::error::RecvError;

use crate::gitlab::pipeline_is_live;
use crate::gitlab::realtime::{RealtimeEvent, RealtimeTopic};
use crate::nav::Screen;

use super::super::super::repo_cache::RepoCache;
use super::super::super::state::{ProjectInvalidation, SWR_REVALIDATE_AGE};
use super::ProjectOverviewView;

const RT_DEBOUNCE_MS: u64 = 350;
const RECONNECT_RESYNC_COOLDOWN: Duration = Duration::from_secs(2);

impl ProjectOverviewView {
    pub fn active_realtime_lease_count(&self) -> usize { self.rt_leases.len() }

    pub(super) fn stop_overview_realtime(&mut self) {
        self.rt_leases.clear();
        (self.rt_task, self.rt_debounce_task) = (None, None);
        (self.rt_dirty_repo, self.rt_dirty_commit) = (false, false);
    }

    pub(super) fn sync_overview_realtime(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let (active, project_id, has_hub) = {
            let st = self.state.read(cx);
            (
                st.is_tab_screen_active(tab_id, Screen::ProjectOverview),
                st.tab(tab_id).and_then(|t| t.project.as_ref().map(|p| p.id)),
                st.realtime.is_some(),
            )
        };
        if !active || project_id.is_none() || !has_hub {
            self.stop_overview_realtime();
            return;
        }
        let project_id = project_id.unwrap();
        self.ensure_overview_rt_listener(cx);

        let mut desired = HashSet::new();
        desired.insert(RealtimeTopic::CiPipelineStatuses { project_id });
        if let Some(p) = self.latest_commit.as_ref().and_then(|c| c.last_pipeline.as_ref()).filter(|p| pipeline_is_live(&p.status)) {
            desired.insert(RealtimeTopic::CiPipelineStatus { pipeline_id: p.id });
        }
        if let Some(hub) = self.state.read(cx).realtime.as_ref() {
            for topic in &desired {
                if !self.rt_leases.contains_key(topic) {
                    self.rt_leases.insert(topic.clone(), hub.subscribe(topic.clone()));
                }
            }
        }
        self.rt_leases.retain(|topic, _| desired.contains(topic));
    }

    fn ensure_overview_rt_listener(&mut self, cx: &mut Context<Self>) {
        if self.rt_task.is_some() { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let (Some(hub), Some(tab)) = (st.realtime.as_ref(), st.tab(tab_id)) else { return; };
        let Some(project_id) = tab.project.as_ref().map(|p| p.id) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let mut rx = hub.events();
        self.rt_task = Some(cx.spawn(async move |this, cx| loop {
            match rx.recv().await {
                Ok(ev) => if !matches!(this.update(cx, |v, cx| v.handle_overview_rt_event(ev, h_ep, p_ep, project_id, cx)), Ok(true)) { break; },
                Err(RecvError::Lagged(_)) => if !matches!(this.update(cx, |v, cx| v.handle_overview_rt_lagged(h_ep, p_ep, cx)), Ok(true)) { break; },
                Err(RecvError::Closed) => { let _ = this.update(cx, |v, _| v.rt_task = None); break; }
            }
        }));
    }

    fn is_overview_rt_ctx_valid(&self, h_ep: u64, p_ep: u64, cx: &Context<Self>) -> bool {
        let cur = self.state.read(cx);
        cur.host_epoch == h_ep
            && cur.is_tab_screen_active(self.tab_id, Screen::ProjectOverview)
            && cur.tab(self.tab_id).is_some_and(|t| t.project_epoch == p_ep)
    }

    fn handle_overview_rt_lagged(&mut self, h_ep: u64, p_ep: u64, cx: &mut Context<Self>) -> bool {
        if !self.is_overview_rt_ctx_valid(h_ep, p_ep, cx) { self.rt_task = None; return false; }
        self.schedule_rt_refresh(true, true, cx);
        self.sync_overview_realtime(cx);
        true
    }

    fn handle_overview_rt_event(
        &mut self, ev: RealtimeEvent, h_ep: u64, p_ep: u64, project_id: u64, cx: &mut Context<Self>,
    ) -> bool {
        if ev.host_epoch() != h_ep || !self.is_overview_rt_ctx_valid(h_ep, p_ep, cx) {
            self.rt_task = None;
            return false;
        }
        match ev {
            RealtimeEvent::PipelineUpdated { project_id: ev_pid, pipeline_id, status, .. } => {
                if ev_pid.is_some_and(|pid| pid != project_id) { return true; }
                if let Some(pipe) = self.latest_commit.as_mut().and_then(|c| c.last_pipeline.as_mut()).filter(|p| p.id == pipeline_id) {
                    if pipe.status != status {
                        pipe.status = status;
                        self.sync_overview_realtime(cx);
                        cx.notify();
                    }
                } else {
                    if let Some(origin) = self.state.read(cx).gitlab.as_ref().map(|c| c.origin().ascii_serialization())
                        && let Some(cache) = cx.try_global::<RepoCache>().cloned()
                    {
                        cache.invalidate_project(&origin, project_id);
                    }
                    self.schedule_rt_refresh(true, true, cx);
                }
            }
            RealtimeEvent::Reconnected { .. } => {
                let now = Instant::now();
                let ready = self.rt_last_resync.is_none_or(|t| now.saturating_duration_since(t) >= RECONNECT_RESYNC_COOLDOWN);
                self.sync_overview_realtime(cx);
                if ready { self.rt_last_resync = Some(now); self.schedule_rt_refresh(true, true, cx); }
            }
            RealtimeEvent::TopicStateChanged { .. } | RealtimeEvent::TransportStateChanged { .. } | RealtimeEvent::CapabilityChanged { .. } => {
                self.sync_overview_realtime(cx);
            }
            _ => {}
        }
        true
    }

    fn schedule_rt_refresh(&mut self, repo: bool, commit: bool, cx: &mut Context<Self>) {
        self.rt_dirty_repo |= repo;
        self.rt_dirty_commit |= commit;
        if self.rt_debounce_task.is_some() { return; }
        self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(RT_DEBOUNCE_MS)).await;
            let _ = this.update(cx, |v, cx| {
                v.rt_debounce_task = None;
                let (do_repo, do_commit) = (v.rt_dirty_repo, v.rt_dirty_commit);
                (v.rt_dirty_repo, v.rt_dirty_commit) = (false, false);
                if !v.state.read(cx).is_tab_screen_active(v.tab_id, Screen::ProjectOverview) { return; }
                if do_repo { v.load_all_silent(cx); } else if do_commit { v.load_latest_commit(true, cx); }
            });
        }));
    }

    pub(super) fn on_project_invalidated(&mut self, scope: ProjectInvalidation, cx: &mut Context<Self>) {
        if scope.repo || scope.releases {
            (self.dirty_repo, self.dirty_commit) = (true, true);
        } else if scope.pipelines {
            self.dirty_commit = true;
        } else {
            return;
        }
        if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::ProjectOverview) {
            self.maybe_revalidate_on_activate(cx);
        }
    }

    pub(super) fn maybe_revalidate_on_activate(&mut self, cx: &mut Context<Self>) {
        self.sync_overview_realtime(cx);
        if self.entries.is_empty() && !self.tree_loading {
            (self.dirty_repo, self.dirty_commit) = (false, false);
            self.load_all(false, cx);
            return;
        }
        let stale = self.last_loaded_at.is_none_or(|t| t.elapsed() >= SWR_REVALIDATE_AGE);
        if self.dirty_repo || stale {
            (self.dirty_repo, self.dirty_commit) = (false, false);
            self.load_all_silent(cx);
        } else if self.dirty_commit {
            self.dirty_commit = false;
            self.load_latest_commit(true, cx);
        }
    }
}
