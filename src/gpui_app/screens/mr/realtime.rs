use std::collections::HashSet;
use std::time::Duration;

use gpui_kit::Context;
use tokio::sync::broadcast::error::RecvError;

use crate::gitlab::realtime::{CapabilityKind, RealtimeTopic};
use crate::gitlab::{mr_merge_status_pending, pipeline_is_live};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::detail_loader::apply_mergeability_snapshot_live;
use super::MergeRequestsView;

pub(crate) const MAX_LIST_PIPELINE_LEASES: usize = 8;
const MAX_MERGEABILITY_RECHECKS: usize = 4;
const MERGEABILITY_RECHECK_DELAY: Duration = Duration::from_millis(1500);

impl MergeRequestsView {
    pub fn active_realtime_lease_count(&self) -> usize {
        self.rt_leases.len()
    }

    pub(crate) fn stop_mr_realtime(&mut self) {
        self.rt_leases.clear();
        (self.rt_task, self.rt_debounce_task) = (None, None);
        (self.rt_dirty_flags, self.rt_refresh_in_flight) = (0, false);
    }

    pub(crate) fn sync_mr_realtime(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let (active, project_id, has_hub) = {
            let st = self.state.read(cx);
            let act = st.is_tab_screen_active(tab_id, Screen::MergeRequests);
            let pid = st.tab(tab_id).and_then(|t| t.project.as_ref().map(|p| p.id));
            (act, pid, st.realtime.is_some())
        };
        if !active || project_id.is_none() {
            self.stop_mr_realtime();
            return;
        }
        let project_id = project_id.unwrap();
        if !has_hub {
            self.stop_mr_realtime();
            self.reconcile_mr_fallbacks(project_id, cx);
            return;
        }

        // Subscribe to hub events BEFORE dispatching HubCmd::Subscribe to avoid missing early transitions.
        self.ensure_mr_rt_listener(cx);
        let desired = self.desired_mr_topics(project_id, cx);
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
        self.reconcile_mr_fallbacks(project_id, cx);
    }

    fn desired_mr_topics(&self, project_id: u64, cx: &Context<Self>) -> HashSet<RealtimeTopic> {
        let mut desired = HashSet::new();
        if let Some(mr) = &self.selected {
            desired.insert(RealtimeTopic::MrMergeStatus { mr_id: mr.id });
            desired.insert(RealtimeTopic::MrApprovalState { mr_id: mr.id });
            desired.insert(RealtimeTopic::MrReviewers { mr_id: mr.id });
            desired.insert(RealtimeTopic::MrDiffGenerated { mr_id: mr.id });
            desired.insert(RealtimeTopic::IssuableTitle { issuable_type: "merge_request", issuable_id: mr.id });
            desired.insert(RealtimeTopic::IssuableDescription { issuable_type: "merge_request", issuable_id: mr.id });
            desired.insert(RealtimeTopic::IssuableAssignees { issuable_type: "merge_request", issuable_id: mr.id });
            desired.insert(RealtimeTopic::IssuableLabels { issuable_type: "merge_request", issuable_id: mr.id });
            desired.insert(RealtimeTopic::IssuableMilestone { issuable_type: "merge_request", issuable_id: mr.id });
            desired.insert(RealtimeTopic::IssuableTodo { issuable_type: "merge_request", issuable_id: mr.id });
            desired.insert(RealtimeTopic::CiPipelineCreationRequests { mr_id: mr.id });
            desired.insert(RealtimeTopic::NoteableNotes {
                project_id,
                noteable_type: "merge_request",
                noteable_id: mr.id,
            });
            let head_pipe = mr.head_pipeline.as_ref().or_else(|| self.mr_pipelines.first());
            if let Some(hp) = head_pipe.filter(|p| pipeline_is_live(&p.status)) {
                desired.insert(RealtimeTopic::CiPipelineStatus { pipeline_id: hp.id });
            }
        } else {
            desired.insert(RealtimeTopic::CiPipelineStatuses { project_id });
            let tier1 = self
                .state
                .read(cx)
                .realtime
                .as_ref()
                .is_some_and(|h| h.capability_supported(CapabilityKind::CiPipelineStatuses));
            if !tier1 {
                for hp in self
                    .mrs
                    .iter()
                    .filter_map(|m| m.head_pipeline.as_ref().filter(|p| pipeline_is_live(&p.status)))
                    .take(MAX_LIST_PIPELINE_LEASES)
                {
                    desired.insert(RealtimeTopic::CiPipelineStatus { pipeline_id: hp.id });
                }
            }
        }
        desired
    }

    fn reconcile_mr_fallbacks(&mut self, project_id: u64, cx: &mut Context<Self>) {
        if let Some(mr) = self.selected.clone() {
            if mr_merge_status_pending(&mr, &self.mergeability_checks) {
                let live = self.state.read(cx).realtime.as_ref().is_some_and(|h| {
                    h.is_topic_live(&RealtimeTopic::MrMergeStatus { mr_id: mr.id })
                });
                if live {
                    self.recheck_task = None;
                } else if self.recheck_task.is_none() {
                    self.schedule_mergeability_recheck(mr.iid, cx);
                }
            } else {
                self.recheck_task = None;
            }
            return;
        }
        let covered = self.live_mr_pipelines_covered_by_ws(project_id, self.state.read(cx).realtime.as_ref());
        let has_live = self.mrs.iter().any(|m| m.head_pipeline.as_ref().is_some_and(|p| pipeline_is_live(&p.status)));
        if covered && self.list_pipelines_hydrated {
            self.pipelines_hydrate_task = None;
        } else if self.pipelines_hydrate_task.is_none() && (!self.list_pipelines_hydrated || (!covered && has_live)) && !self.mrs.is_empty() {
            self.hydrate_list_pipelines(cx);
        }
    }

    fn ensure_mr_rt_listener(&mut self, cx: &mut Context<Self>) {
        if self.rt_task.is_some() { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let (Some(hub), Some(tab)) = (st.realtime.as_ref(), st.tab(tab_id)) else { return; };
        let Some(project_id) = tab.project.as_ref().map(|p| p.id) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let mut rx = hub.events();
        self.rt_task = Some(cx.spawn(async move |this, cx| loop {
            match rx.recv().await {
                Ok(ev) => if !matches!(this.update(cx, |v, cx| v.handle_mr_rt_event(ev, h_ep, p_ep, project_id, cx)), Ok(true)) { break; },
                Err(RecvError::Lagged(_)) => if !matches!(this.update(cx, |v, cx| v.handle_mr_rt_lagged(h_ep, p_ep, cx)), Ok(true)) { break; },
                Err(RecvError::Closed) => {
                    let _ = this.update(cx, |v, _| v.rt_task = None);
                    break;
                }
            }
        }));
    }

    pub(crate) fn schedule_mergeability_recheck(&mut self, iid: u64, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode || !st.is_tab_screen_active(tab_id, Screen::MergeRequests) { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.recheck_task = Some(cx.spawn(async move |this, cx| {
            for _ in 0..MAX_MERGEABILITY_RECHECKS {
                cx.background_executor().timer(MERGEABILITY_RECHECK_DELAY).await;
                let (c, proj_path) = (client.clone(), project.path_with_namespace.clone());
                let res = spawn_tokio(async move {
                    let (d, s) = tokio::join!(c.merge_request_detail(project.id, iid), c.mr_mergeability_checks(&proj_path, iid));
                    (d.ok(), s)
                }).await;
                let mut done = true;
                let _ = this.update(cx, |view, cx| {
                    let cur = view.state.read(cx);
                    if cur.host_epoch != h_ep || !cur.is_tab_screen_active(tab_id, Screen::MergeRequests)
                        || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep)
                        || view.selected.as_ref().map(|m| m.iid) != Some(iid)
                    {
                        view.recheck_task = None;
                        return;
                    }
                    if let Ok((Some(mut fresh), snap)) = res {
                        apply_mergeability_snapshot_live(&mut fresh, &mut view.mergeability_checks, snap);
                        done = !mr_merge_status_pending(&fresh, &view.mergeability_checks);
                        view.selected = Some(fresh);
                        view.overview_list.remeasure_items(1..2);
                        view.sync_summary(cx);
                        cx.notify();
                    }
                    if done { view.recheck_task = None; }
                });
                if done { break; }
            }
            let _ = this.update(cx, |view, _| view.recheck_task = None);
        }));
    }
}
