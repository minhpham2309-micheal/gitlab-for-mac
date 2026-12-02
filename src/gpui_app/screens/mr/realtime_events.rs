use std::time::{Duration, Instant};

use gpui_kit::Context;

use crate::gitlab::realtime::RealtimeEvent;
use crate::nav::Screen;

use super::realtime_flush::{
    DIRTY_APPROVALS, DIRTY_DETAIL, DIRTY_DIFFS_COMMITS, DIRTY_DISCUSSIONS, DIRTY_LIST_HYDRATE,
    DIRTY_MERGEABILITY, DIRTY_PIPELINES,
};
use super::MergeRequestsView;

const RECONNECT_RESYNC_COOLDOWN: Duration = Duration::from_secs(2);

impl MergeRequestsView {
    fn is_mr_rt_ctx_valid(&self, h_ep: u64, p_ep: u64, cx: &Context<Self>) -> bool {
        let cur = self.state.read(cx);
        cur.host_epoch == h_ep
            && cur.is_tab_screen_active(self.tab_id, Screen::MergeRequests)
            && cur.tab(self.tab_id).is_some_and(|t| t.project_epoch == p_ep)
    }

    pub(super) fn handle_mr_rt_lagged(&mut self, h_ep: u64, p_ep: u64, cx: &mut Context<Self>) -> bool {
        if !self.is_mr_rt_ctx_valid(h_ep, p_ep, cx) {
            self.rt_task = None;
            return false;
        }
        let flags = if self.selected.is_some() {
            DIRTY_DETAIL | DIRTY_MERGEABILITY | DIRTY_APPROVALS | DIRTY_DISCUSSIONS | DIRTY_PIPELINES
        } else {
            DIRTY_LIST_HYDRATE
        };
        self.mark_mr_dirty(flags, cx);
        self.sync_mr_realtime(cx);
        true
    }

    pub(super) fn handle_mr_rt_event(
        &mut self,
        ev: RealtimeEvent,
        h_ep: u64,
        p_ep: u64,
        project_id: u64,
        cx: &mut Context<Self>,
    ) -> bool {
        if ev.host_epoch() != h_ep || !self.is_mr_rt_ctx_valid(h_ep, p_ep, cx) {
            self.rt_task = None;
            return false;
        }
        let sel_id = self.selected.as_ref().map(|m| m.id);
        match ev {
            RealtimeEvent::PipelineUpdated { project_id: ev_pid, pipeline_id, status, .. } => {
                self.on_mr_pipeline_event(project_id, ev_pid, pipeline_id, status, cx);
            }
            RealtimeEvent::MrMergeStatusUpdated { mr_id, .. } if sel_id == Some(mr_id) => {
                self.mark_mr_dirty(DIRTY_DETAIL | DIRTY_MERGEABILITY, cx);
            }
            RealtimeEvent::MrApprovalStateUpdated { mr_id, .. } if sel_id == Some(mr_id) => {
                self.mark_mr_dirty(DIRTY_DETAIL | DIRTY_APPROVALS | DIRTY_MERGEABILITY, cx);
            }
            RealtimeEvent::MrReviewersUpdated { mr_id, .. } if sel_id == Some(mr_id) => {
                self.mark_mr_dirty(DIRTY_DETAIL | DIRTY_MERGEABILITY, cx);
            }
            RealtimeEvent::MrDiffGenerated { mr_id, .. } if sel_id == Some(mr_id) => {
                self.mark_mr_dirty(
                    DIRTY_DETAIL | DIRTY_MERGEABILITY | DIRTY_DIFFS_COMMITS | DIRTY_PIPELINES,
                    cx,
                );
            }
            RealtimeEvent::IssuableMetadataUpdated { issuable_id, .. } if sel_id == Some(issuable_id) => {
                self.mark_mr_dirty(DIRTY_DETAIL | DIRTY_MERGEABILITY, cx);
            }
            RealtimeEvent::IssuableTodoUpdated { issuable_id, .. } if sel_id == Some(issuable_id) => {
                self.state.update(cx, |s, cx| s.notify_todos_changed(cx));
                self.mark_mr_dirty(DIRTY_DETAIL, cx);
            }
            RealtimeEvent::MrPipelineCreationUpdated { mr_id, creating, pipeline_id, .. }
                if sel_id == Some(mr_id) =>
            {
                if self.pipeline_creating != creating {
                    self.pipeline_creating = creating;
                    self.overview_list.remeasure_items(1..2);
                    cx.notify();
                }
                if !creating || pipeline_id.is_some() {
                    self.mark_mr_dirty(DIRTY_DETAIL | DIRTY_PIPELINES | DIRTY_MERGEABILITY, cx);
                }
            }
            RealtimeEvent::NoteableNotesUpdated { project_id: ev_pid, noteable_id, .. }
                if ev_pid == project_id && sel_id == Some(noteable_id) =>
            {
                self.mark_mr_dirty(DIRTY_DETAIL | DIRTY_DISCUSSIONS | DIRTY_MERGEABILITY, cx);
            }
            RealtimeEvent::TopicStateChanged { .. }
            | RealtimeEvent::TransportStateChanged { .. }
            | RealtimeEvent::CapabilityChanged { .. } => {
                self.sync_mr_realtime(cx);
            }
            RealtimeEvent::Reconnected { .. } => {
                let now = Instant::now();
                let ready = self
                    .rt_last_resync
                    .is_none_or(|t| now.saturating_duration_since(t) >= RECONNECT_RESYNC_COOLDOWN);
                self.sync_mr_realtime(cx);
                if ready {
                    self.rt_last_resync = Some(now);
                    let flags = if self.selected.is_some() {
                        DIRTY_DETAIL | DIRTY_MERGEABILITY | DIRTY_APPROVALS | DIRTY_DISCUSSIONS | DIRTY_PIPELINES
                    } else {
                        DIRTY_LIST_HYDRATE
                    };
                    self.mark_mr_dirty(flags, cx);
                }
            }
            _ => {}
        }
        true
    }

    fn on_mr_pipeline_event(
        &mut self,
        project_id: u64,
        ev_pid: Option<u64>,
        pipeline_id: u64,
        status: String,
        cx: &mut Context<Self>,
    ) {
        let mut matched_list = false;
        for mr in &mut self.mrs {
            if let Some(hp) = mr.head_pipeline.as_mut().filter(|p| p.id == pipeline_id) {
                hp.status = status.clone();
                matched_list = true;
            }
        }
        if let Some(sel) = self.selected.as_mut() {
            let mut matched_detail = false;
            if let Some(hp) = sel.head_pipeline.as_mut().filter(|p| p.id == pipeline_id) {
                hp.status = status.clone();
                matched_detail = true;
            }
            for p in &mut self.mr_pipelines {
                if p.id == pipeline_id {
                    p.status = status.clone();
                    matched_detail = true;
                }
            }
            if matched_detail {
                self.overview_list.remeasure_items(1..2);
                self.mark_mr_dirty(DIRTY_DETAIL | DIRTY_PIPELINES | DIRTY_MERGEABILITY, cx);
                cx.notify();
            }
        } else if matched_list {
            self.sync_mr_realtime(cx);
            cx.notify();
        } else if ev_pid == Some(project_id) && !self.mrs.is_empty() {
            self.mark_mr_dirty(DIRTY_LIST_HYDRATE, cx);
        }
    }
}
