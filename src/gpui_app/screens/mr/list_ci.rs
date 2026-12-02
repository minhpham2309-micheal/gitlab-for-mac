use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::Context;

use crate::gitlab::realtime::{RealtimeHub, RealtimeTopic};
use crate::gitlab::{pipeline_is_live, MrPipelineTarget, Pipeline};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::realtime::MAX_LIST_PIPELINE_LEASES;
use super::MergeRequestsView;

const LIVE_MR_POLL_SECS: u64 = 5;

impl MergeRequestsView {
    pub(crate) fn live_mr_pipelines_covered_by_ws(
        &self,
        project_id: u64,
        hub: Option<&RealtimeHub>,
    ) -> bool {
        let Some(hub) = hub else {
            return false;
        };
        if hub.is_topic_live(&RealtimeTopic::CiPipelineStatuses { project_id }) {
            return true;
        }
        let live_ids: Vec<u64> = self
            .mrs
            .iter()
            .filter_map(|m| m.head_pipeline.as_ref().filter(|p| pipeline_is_live(&p.status)).map(|p| p.id))
            .collect();
        if live_ids.is_empty() {
            return true;
        }
        live_ids.len() <= MAX_LIST_PIPELINE_LEASES
            && live_ids
                .iter()
                .all(|&id| hub.is_topic_live(&RealtimeTopic::CiPipelineStatus { pipeline_id: id }))
    }

    pub(crate) fn apply_hydrated_pipelines(&mut self, map: HashMap<u64, Pipeline>) -> bool {
        let mut changed = false;
        for mr in &mut self.mrs {
            if let Some(pipe) = map.get(&mr.iid) {
                let same = mr
                    .head_pipeline
                    .as_ref()
                    .is_some_and(|cur| cur.id == pipe.id && cur.status == pipe.status);
                if !same {
                    mr.head_pipeline = Some(pipe.clone());
                    changed = true;
                }
            }
        }
        changed
    }

    pub(crate) fn hydrate_list_pipelines(&mut self, cx: &mut Context<Self>) {
        self.pipelines_hydrate_task = None;
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode
            || !st.is_tab_screen_active(tab_id, Screen::MergeRequests)
            || self.selected.is_some()
        {
            return;
        }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let targets: Vec<MrPipelineTarget> = self
            .mrs
            .iter()
            .filter(|m| m.head_pipeline.is_none())
            .map(|m| MrPipelineTarget {
                iid: m.iid,
                sha: m.sha.clone(),
                source_branch: m.source_branch.clone(),
            })
            .collect();
        let has_live = self
            .mrs
            .iter()
            .any(|m| m.head_pipeline.as_ref().is_some_and(|p| pipeline_is_live(&p.status)));
        let ws_covered = self.live_mr_pipelines_covered_by_ws(project.id, st.realtime.as_ref());
        if targets.is_empty() {
            self.list_pipelines_hydrated = true;
            if !has_live || ws_covered {
                return;
            }
        }

        self.pipelines_hydrate_task = Some(cx.spawn(async move |this, cx| {
            if !targets.is_empty() {
                let c = client.clone();
                let res = spawn_tokio(async move {
                    c.hydrate_mr_head_pipelines(project.id, targets).await
                })
                .await;
                let keep = this.update(cx, |v, cx| {
                    let (same_ctx, on_list) = {
                        let cur = v.state.read(cx);
                        (
                            cur.host_epoch == h_ep && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep),
                            cur.is_tab_screen_active(tab_id, Screen::MergeRequests) && v.selected.is_none(),
                        )
                    };
                    if !same_ctx {
                        v.pipelines_hydrate_task = None;
                        return false;
                    }
                    v.list_pipelines_hydrated = true;
                    if let Ok(map) = res && v.apply_hydrated_pipelines(map) {
                        cx.notify();
                    }
                    v.sync_mr_realtime(cx);
                    if !on_list {
                        v.pipelines_hydrate_task = None;
                        return false;
                    }
                    let covered = v.live_mr_pipelines_covered_by_ws(project.id, v.state.read(cx).realtime.as_ref());
                    if covered {
                        v.pipelines_hydrate_task = None;
                        return false;
                    }
                    true
                });
                if !matches!(keep, Ok(true)) { return; }
            }

            loop {
                let Ok(live_iids) = this.read_with(cx, |v, cx| {
                    let cur = v.state.read(cx);
                    if cur.host_epoch != h_ep
                        || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep)
                        || !cur.is_tab_screen_active(tab_id, Screen::MergeRequests)
                        || v.selected.is_some()
                        || v.live_mr_pipelines_covered_by_ws(project.id, cur.realtime.as_ref())
                    {
                        return Vec::new();
                    }
                    v.mrs
                        .iter()
                        .filter(|m| m.head_pipeline.as_ref().is_some_and(|p| pipeline_is_live(&p.status)))
                        .map(|m| m.iid)
                        .collect::<Vec<_>>()
                }) else { break; };
                if live_iids.is_empty() {
                    let _ = this.update(cx, |v, _| v.pipelines_hydrate_task = None);
                    break;
                }

                cx.background_executor().timer(Duration::from_secs(LIVE_MR_POLL_SECS)).await;
                let c = client.clone();
                let res = spawn_tokio(async move {
                    c.fetch_mr_latest_pipelines(project.id, live_iids).await
                })
                .await;
                let keep = this.update(cx, |v, cx| {
                    let (same_ctx, on_list) = {
                        let cur = v.state.read(cx);
                        (
                            cur.host_epoch == h_ep && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep),
                            cur.is_tab_screen_active(tab_id, Screen::MergeRequests) && v.selected.is_none(),
                        )
                    };
                    if !same_ctx || !on_list {
                        v.pipelines_hydrate_task = None;
                        return false;
                    }
                    if let Ok(map) = res && v.apply_hydrated_pipelines(map) {
                        v.sync_mr_realtime(cx);
                        cx.notify();
                    }
                    true
                });
                if !matches!(keep, Ok(true)) { break; }
            }
        }));
    }
}
