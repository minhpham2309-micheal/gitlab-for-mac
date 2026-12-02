use std::time::Duration;

use gpui_kit::Context;

use crate::gitlab::GitLab;
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::realtime_apply::LiveDetailPayload;
use super::MergeRequestsView;

pub(crate) const DIRTY_DETAIL: u8 = 1 << 0;
pub(crate) const DIRTY_MERGEABILITY: u8 = 1 << 1;
pub(crate) const DIRTY_APPROVALS: u8 = 1 << 2;
pub(crate) const DIRTY_DISCUSSIONS: u8 = 1 << 3;
pub(crate) const DIRTY_DIFFS_COMMITS: u8 = 1 << 4;
pub(crate) const DIRTY_PIPELINES: u8 = 1 << 5;
pub(crate) const DIRTY_LIST_HYDRATE: u8 = 1 << 6;

const MR_RT_DEBOUNCE_MS: u64 = 350;

impl MergeRequestsView {
    pub(crate) fn mark_mr_dirty(&mut self, flags: u8, cx: &mut Context<Self>) {
        self.rt_dirty_flags |= flags;
        if self.rt_refresh_in_flight || self.rt_debounce_task.is_some() {
            return;
        }
        self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(MR_RT_DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |v, cx| {
                v.rt_debounce_task = None;
                v.flush_mr_dirty(cx);
            });
        }));
    }

    fn flush_mr_dirty(&mut self, cx: &mut Context<Self>) {
        if self.rt_dirty_flags == 0 || self.rt_refresh_in_flight {
            return;
        }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode || !st.is_tab_screen_active(tab_id, Screen::MergeRequests) {
            self.rt_dirty_flags = 0;
            return;
        }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let flags = self.rt_dirty_flags;
        self.rt_dirty_flags = 0;

        if self.selected.is_none() {
            if flags & DIRTY_LIST_HYDRATE != 0 {
                let iids: Vec<u64> = self.mrs.iter().map(|m| m.iid).collect();
                if iids.is_empty() { return; }
                self.rt_refresh_in_flight = true;
                self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
                    let res = spawn_tokio(async move {
                        client.fetch_mr_latest_pipelines(project.id, iids).await
                    })
                    .await;
                    let _ = this.update(cx, |v, cx| {
                        v.rt_debounce_task = None;
                        v.rt_refresh_in_flight = false;
                        let cur = v.state.read(cx);
                        if cur.host_epoch == h_ep
                            && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep)
                            && v.selected.is_none()
                            && let Ok(map) = res
                            && v.apply_hydrated_pipelines(map)
                        {
                            v.sync_mr_realtime(cx);
                            cx.notify();
                        }
                        if v.rt_dirty_flags != 0 { v.mark_mr_dirty(0, cx); }
                    });
                }));
            }
            return;
        }

        let Some(mr) = self.selected.clone() else { return; };
        let (iid, refresh_gen) = (mr.iid, self.detail_refresh_gen);
        self.rt_refresh_in_flight = true;
        self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                fetch_live_detail(&client, project.id, &project.path_with_namespace, iid, flags).await
            })
            .await;
            let _ = this.update(cx, |v, cx| {
                v.rt_debounce_task = None;
                v.rt_refresh_in_flight = false;
                let cur = v.state.read(cx);
                let ok_ctx = cur.host_epoch == h_ep
                    && cur.is_tab_screen_active(tab_id, Screen::MergeRequests)
                    && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep)
                    && v.selected.as_ref().is_some_and(|m| m.iid == iid)
                    && v.detail_refresh_gen == refresh_gen;
                if ok_ctx && let Ok(payload) = res {
                    v.apply_live_detail(iid, payload, cx);
                }
                if v.rt_dirty_flags != 0 { v.mark_mr_dirty(0, cx); }
            });
        }));
    }
}

async fn fetch_live_detail(
    client: &GitLab,
    project_id: u64,
    project_path: &str,
    iid: u64,
    flags: u8,
) -> LiveDetailPayload {
    let need_detail = flags & (DIRTY_DETAIL | DIRTY_APPROVALS | DIRTY_DISCUSSIONS | DIRTY_MERGEABILITY) != 0;
    let need_checks = flags & (DIRTY_MERGEABILITY | DIRTY_DETAIL | DIRTY_APPROVALS | DIRTY_DISCUSSIONS) != 0;
    let need_approvals = flags & DIRTY_APPROVALS != 0;
    let need_discussions = flags & DIRTY_DISCUSSIONS != 0;
    let need_diffs = flags & DIRTY_DIFFS_COMMITS != 0;
    let need_pipes = flags & (DIRTY_PIPELINES | DIRTY_DIFFS_COMMITS) != 0;

    let (detail, checks, approvals, discussions, diffs, commits, pipelines) = tokio::join!(
        async { if need_detail { client.merge_request_detail(project_id, iid).await.ok() } else { None } },
        async { if need_checks { client.mr_mergeability_checks(project_path, iid).await } else { None } },
        async { if need_approvals { client.mr_approvals(project_id, iid).await.ok().flatten() } else { None } },
        async { if need_discussions { client.mr_discussions(project_id, iid).await.ok() } else { None } },
        async { if need_diffs { client.merge_request_diffs(project_id, iid).await.ok() } else { None } },
        async { if need_diffs { client.mr_commits(project_id, iid).await.ok() } else { None } },
        async { if need_pipes { client.mr_pipelines(project_id, iid).await.ok() } else { None } },
    );

    let head_pid = detail
        .as_ref()
        .and_then(|m| m.head_pipeline.as_ref().map(|p| p.id))
        .or_else(|| pipelines.as_ref().and_then(|ps| ps.first().map(|p| p.id)));
    let (jobs, bridges, test_summary) = match (need_pipes, head_pid) {
        (true, Some(pid)) => {
            let (j, b, ts) = tokio::join!(
                client.pipeline_jobs_all(project_id, pid),
                client.pipeline_bridges(project_id, pid),
                client.pipeline_test_report_summary(project_id, pid),
            );
            (j.ok(), Some(b.unwrap_or_default()), Some(ts.ok().flatten()))
        }
        _ => (None, None, None),
    };

    LiveDetailPayload {
        detail,
        checks,
        approvals,
        discussions,
        diffs,
        commits,
        pipelines,
        jobs,
        bridges,
        test_summary,
    }
}
