use std::collections::HashSet;
use std::time::{Duration, Instant};

use gpui_kit::Context;
use tokio::sync::broadcast::error::RecvError;

use crate::gitlab::pipeline_is_live;
use crate::gitlab::realtime::{CapabilityKind, RealtimeEvent, RealtimeTopic};
use crate::nav::Screen;

use super::super::super::state::{ProjectInvalidation, SWR_REVALIDATE_AGE};
use super::commits::CommitsView;

const MAX_COMMIT_PIPELINE_LEASES: usize = 8;
const RT_DEBOUNCE_MS: u64 = 350;
const RECONNECT_RESYNC_COOLDOWN: Duration = Duration::from_secs(2);

impl CommitsView {
    pub fn active_realtime_lease_count(&self) -> usize { self.rt_leases.len() }

    pub(super) fn stop_commits_realtime(&mut self) {
        self.rt_leases.clear();
        (self.rt_task, self.rt_debounce_task) = (None, None);
    }

    pub(super) fn sync_commits_realtime(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let (active, project_id, has_hub) = {
            let st = self.state.read(cx);
            (
                st.is_tab_screen_active(tab_id, Screen::Commits),
                st.tab(tab_id).and_then(|t| t.project.as_ref().map(|p| p.id)),
                st.realtime.is_some(),
            )
        };
        if !active || project_id.is_none() || !has_hub {
            self.stop_commits_realtime();
            return;
        }
        let project_id = project_id.unwrap();
        self.ensure_commits_rt_listener(cx);

        let mut desired = HashSet::new();
        desired.insert(RealtimeTopic::CiPipelineStatuses { project_id });
        let tier1 = self
            .state
            .read(cx)
            .realtime
            .as_ref()
            .is_some_and(|h| h.capability_supported(CapabilityKind::CiPipelineStatuses));
        if !tier1 {
            for &(pid, _) in self.sha_pipelines.values().filter(|(_, s)| pipeline_is_live(s)).take(MAX_COMMIT_PIPELINE_LEASES) {
                desired.insert(RealtimeTopic::CiPipelineStatus { pipeline_id: pid });
            }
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

    fn ensure_commits_rt_listener(&mut self, cx: &mut Context<Self>) {
        if self.rt_task.is_some() { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let (Some(hub), Some(tab)) = (st.realtime.as_ref(), st.tab(tab_id)) else { return; };
        let Some(project_id) = tab.project.as_ref().map(|p| p.id) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let mut rx = hub.events();
        self.rt_task = Some(cx.spawn(async move |this, cx| loop {
            match rx.recv().await {
                Ok(ev) => if !matches!(this.update(cx, |v, cx| v.handle_commits_rt_event(ev, h_ep, p_ep, project_id, cx)), Ok(true)) { break; },
                Err(RecvError::Lagged(_)) => if !matches!(this.update(cx, |v, cx| v.handle_commits_rt_lagged(h_ep, p_ep, cx)), Ok(true)) { break; },
                Err(RecvError::Closed) => { let _ = this.update(cx, |v, _| v.rt_task = None); break; }
            }
        }));
    }

    fn is_commits_rt_ctx_valid(&self, h_ep: u64, p_ep: u64, cx: &Context<Self>) -> bool {
        let cur = self.state.read(cx);
        cur.host_epoch == h_ep
            && cur.is_tab_screen_active(self.tab_id, Screen::Commits)
            && cur.tab(self.tab_id).is_some_and(|t| t.project_epoch == p_ep)
    }

    fn handle_commits_rt_lagged(&mut self, h_ep: u64, p_ep: u64, cx: &mut Context<Self>) -> bool {
        if !self.is_commits_rt_ctx_valid(h_ep, p_ep, cx) { self.rt_task = None; return false; }
        self.schedule_rt_reload(cx);
        self.sync_commits_realtime(cx);
        true
    }

    fn handle_commits_rt_event(
        &mut self, ev: RealtimeEvent, h_ep: u64, p_ep: u64, project_id: u64, cx: &mut Context<Self>,
    ) -> bool {
        if ev.host_epoch() != h_ep || !self.is_commits_rt_ctx_valid(h_ep, p_ep, cx) {
            self.rt_task = None;
            return false;
        }
        match ev {
            RealtimeEvent::PipelineUpdated { project_id: ev_pid, pipeline_id, status, .. } => {
                if ev_pid.is_some_and(|pid| pid != project_id) { return true; }
                let mut matched = false;
                for (pid, st_val) in self.sha_pipelines.values_mut() {
                    if *pid == pipeline_id {
                        *st_val = status.clone();
                        matched = true;
                    }
                }
                if matched {
                    self.sync_commits_realtime(cx);
                    cx.notify();
                } else if self.page == 1 {
                    self.schedule_rt_reload(cx);
                }
            }
            RealtimeEvent::Reconnected { .. } => {
                let now = Instant::now();
                let ready = self.rt_last_resync.is_none_or(|t| now.saturating_duration_since(t) >= RECONNECT_RESYNC_COOLDOWN);
                self.sync_commits_realtime(cx);
                if ready { self.rt_last_resync = Some(now); self.schedule_rt_reload(cx); }
            }
            RealtimeEvent::TopicStateChanged { .. } | RealtimeEvent::TransportStateChanged { .. } | RealtimeEvent::CapabilityChanged { .. } => {
                self.sync_commits_realtime(cx);
            }
            _ => {}
        }
        true
    }

    fn schedule_rt_reload(&mut self, cx: &mut Context<Self>) {
        if self.rt_debounce_task.is_some() { return; }
        self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(RT_DEBOUNCE_MS)).await;
            let _ = this.update(cx, |v, cx| {
                v.rt_debounce_task = None;
                if v.state.read(cx).is_tab_screen_active(v.tab_id, Screen::Commits) && v.page == 1 {
                    v.load_page(1, false, cx);
                }
            });
        }));
    }

    pub(super) fn on_commits_invalidated(&mut self, scope: ProjectInvalidation, cx: &mut Context<Self>) {
        if !(scope.repo || scope.pipelines) { return; }
        self.dirty = true;
        if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Commits) {
            self.maybe_revalidate_on_activate(cx);
        }
    }

    pub(super) fn maybe_revalidate_on_activate(&mut self, cx: &mut Context<Self>) {
        self.sync_commits_realtime(cx);
        if self.commits.is_empty() && !self.loading {
            self.dirty = false;
            self.load_page(1, false, cx);
            return;
        }
        let stale = self.last_loaded_at.is_none_or(|t| t.elapsed() >= SWR_REVALIDATE_AGE);
        if (self.dirty || stale) && !self.loading {
            self.dirty = false;
            self.load_page(1, false, cx);
        }
    }
}
