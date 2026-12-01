use std::time::Duration;

use gpui_kit::Context;

use crate::gitlab::{
    mr_merge_status_pending, AwardEmoji, Discussion, Job, MergeRequest, MergeabilityCheck,
    MrApprovals, MrListCounts, MrMergeabilitySnapshot, Pipeline, PipelineTestSummary, RawDiff,
    RepoCommit, User,
};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::diff_hl::parse_raw_diffs_individually;
use super::cache::{build_activity_entries, compute_stage_statuses};
use super::MergeRequestsView;

const MAX_MERGEABILITY_RECHECKS: usize = 4;
const MERGEABILITY_RECHECK_DELAY: Duration = Duration::from_millis(1500);

pub(crate) fn apply_mergeability_snapshot(
    mr: &mut MergeRequest,
    snap: Option<MrMergeabilitySnapshot>,
) -> Vec<MergeabilityCheck> {
    let Some(s) = snap else { return Vec::new(); };
    if s.conflicts == Some(true) {
        mr.has_conflicts = Some(true);
    }
    s.checks
}

impl MergeRequestsView {
    pub(crate) fn rebuild_activity_cache(&mut self) {
        self.cached_activity = build_activity_entries(&self.discussions, self.activity_filter, self.activity_desc);
        self.overview_list.reset(4 + self.cached_activity.len());
    }

    pub(crate) fn rebuild_stage_cache(&mut self) {
        self.cached_stages = compute_stage_statuses(&self.head_pipeline_jobs, &self.head_pipeline_bridges);
        self.overview_list.remeasure_items(1..2);
    }

    pub fn open_mr_by_iid(&mut self, iid: u64, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        self.state.update(cx, |s, cx| s.record_mr_detail_for_tab(tab_id, iid, cx));
        if let Some(found) = self.mrs.iter().find(|m| m.iid == iid).cloned() {
            self.select_mr(found, false, cx);
            return;
        }
        self.pending_iid = Some(iid);
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.detail_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                client.merge_request_detail(project.id, iid).await.map_err(|e| e.to_string())
            }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch == h_ep && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep) && let Ok(Ok(mr)) = res {
                    v.pending_iid = None;
                    v.select_mr(mr, false, cx);
                }
            });
        }));
    }

    pub fn select_mr(&mut self, mr: MergeRequest, record_history: bool, cx: &mut Context<Self>) {
        let (tab_id, iid) = (self.tab_id, mr.iid);
        let remove_default = mr.force_remove_source_branch.or(mr.should_remove_source_branch).unwrap_or(false);
        let squash_default = mr.squash.unwrap_or(false);
        self.pipelines_hydrate_task = None;
        self.clear_detail(cx);
        self.selected = Some(mr);
        self.remove_source_branch = remove_default;
        self.squash_commits = squash_default;
        if record_history { self.state.update(cx, |s, cx| s.record_mr_detail_for_tab(tab_id, iid, cx)); }
        self.sync_summary(cx);
        cx.notify();

        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.detail_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                let (detail, checks_snap, diffs, discussions, approvals, commits, pipelines, participants, awards) = tokio::join!(
                    client.merge_request_detail(project.id, iid),
                    client.mr_mergeability_checks(&project.path_with_namespace, iid),
                    client.merge_request_diffs(project.id, iid),
                    client.mr_discussions(project.id, iid),
                    client.mr_approvals(project.id, iid),
                    client.mr_commits(project.id, iid),
                    client.mr_pipelines(project.id, iid),
                    client.mr_participants(project.id, iid),
                    client.mr_award_emojis(project.id, iid),
                );
                let head_pid = detail.as_ref().ok().and_then(|m| m.head_pipeline.as_ref().map(|p| p.id))
                    .or_else(|| pipelines.as_ref().ok().and_then(|ps| ps.first().map(|p| p.id)));
                let (jobs, bridges, test_summary) = match head_pid {
                    Some(pid) => {
                        let (j, b, ts) = tokio::join!(
                            client.pipeline_jobs_all(project.id, pid),
                            client.pipeline_bridges(project.id, pid),
                            client.pipeline_test_report_summary(project.id, pid),
                        );
                        (j.unwrap_or_default(), b.unwrap_or_default(), ts.ok().flatten())
                    }
                    None => (Vec::new(), Vec::new(), None),
                };
                (
                    detail.map_err(|e| e.to_string()), checks_snap, diffs.map_err(|e| e.to_string()),
                    discussions.map_err(|e| e.to_string()), approvals.ok().flatten(),
                    commits.unwrap_or_default(), pipelines.unwrap_or_default(),
                    participants.unwrap_or_default(), awards.unwrap_or_default(),
                    jobs, bridges, test_summary,
                )
            }).await;
            let _ = this.update(cx, |view, cx| {
                let cur = view.state.read(cx);
                let still_sel = view.selected.as_ref().is_some_and(|m| m.iid == iid);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || !still_sel { return; }
                if let Ok((detail_res, checks_snap, diffs_res, disc_res, appr, commits, pipes, parts, awards, jobs, bridges, test_summary)) = res {
                    let mut should_recheck = false;
                    if let Ok(mut full_mr) = detail_res {
                        view.remove_source_branch = full_mr.force_remove_source_branch.or(full_mr.should_remove_source_branch).unwrap_or(false);
                        view.squash_commits = full_mr.squash.unwrap_or(false);
                        view.mergeability_checks = apply_mergeability_snapshot(&mut full_mr, checks_snap);
                        should_recheck = mr_merge_status_pending(&full_mr, &view.mergeability_checks);
                        let latest_pipe = full_mr.head_pipeline.clone().or_else(|| pipes.first().cloned());
                        if let Some(hp) = latest_pipe && let Some(row) = view.mrs.iter_mut().find(|m| m.iid == iid) {
                            row.head_pipeline = Some(hp);
                        }
                        view.selected = Some(full_mr);
                    }
                    match diffs_res {
                        Ok(raw) => {
                            let parsed = parse_raw_diffs_individually(&raw);
                            view.raw_diffs = raw;
                            view.fallback_notices = parsed.fallback_notices;
                            view.has_truncated = parsed.has_truncated;
                            view.diff_state.update(cx, |ds, cx| ds.set_files(parsed.files, cx));
                        }
                        Err(err) => view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                    }
                    match disc_res {
                        Ok(items) => view.discussions = items,
                        Err(err) => view.discussions_error = Some(err),
                    }
                    view.approvals = appr;
                    view.commits = commits;
                    view.mr_pipelines = pipes;
                    view.participants = parts;
                    view.award_emojis = awards;
                    view.head_pipeline_jobs = jobs;
                    view.head_pipeline_bridges = bridges;
                    view.test_summary = test_summary;
                    view.rebuild_stage_cache();
                    view.rebuild_activity_cache();
                    view.sync_summary(cx);
                    if should_recheck { view.schedule_mergeability_recheck(iid, cx); }
                }
                cx.notify();
            });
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
                let c = client.clone();
                let proj_path = project.path_with_namespace.clone();
                let res = spawn_tokio(async move {
                    tokio::time::sleep(MERGEABILITY_RECHECK_DELAY).await;
                    let (detail, snap) = tokio::join!(
                        c.merge_request_detail(project.id, iid),
                        c.mr_mergeability_checks(&proj_path, iid),
                    );
                    (detail.ok(), snap)
                }).await;
                let mut done = true;
                let _ = this.update(cx, |view, cx| {
                    let cur = view.state.read(cx);
                    if cur.host_epoch != h_ep
                        || !cur.is_tab_screen_active(tab_id, Screen::MergeRequests)
                        || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep)
                        || view.selected.as_ref().map(|m| m.iid) != Some(iid)
                    {
                        return;
                    }
                    if let Ok((Some(mut fresh), snap)) = res {
                        view.mergeability_checks = apply_mergeability_snapshot(&mut fresh, snap);
                        done = !mr_merge_status_pending(&fresh, &view.mergeability_checks);
                        view.selected = Some(fresh);
                        view.overview_list.remeasure_items(1..2);
                        view.sync_summary(cx);
                        cx.notify();
                    }
                });
                if done { break; }
            }
        }));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_fixture_data(
        &mut self, mrs: Vec<MergeRequest>, counts: MrListCounts, selected: Option<MergeRequest>,
        discussions: Vec<Discussion>, commits: Vec<RepoCommit>, pipelines: Vec<Pipeline>,
        jobs: Vec<Job>, diffs: Vec<RawDiff>, approvals: Option<MrApprovals>,
        participants: Vec<User>, awards: Vec<AwardEmoji>, cx: &mut Context<Self>,
    ) {
        self.mrs = mrs;
        self.counts = counts;
        self.selected = selected;
        self.discussions = discussions;
        self.commits = commits;
        self.mr_pipelines = pipelines;
        self.head_pipeline_jobs = jobs;
        let parsed = parse_raw_diffs_individually(&diffs);
        self.raw_diffs = diffs;
        self.diff_state.update(cx, |ds, cx| ds.set_files(parsed.files, cx));
        self.approvals = approvals;
        self.participants = participants;
        self.award_emojis = awards;
        self.rebuild_stage_cache();
        self.rebuild_activity_cache();
        self.sync_summary(cx);
        cx.notify();
    }

    pub fn set_fixture_test_summary(&mut self, summary: Option<PipelineTestSummary>, cx: &mut Context<Self>) {
        self.test_summary = summary;
        self.overview_list.remeasure_items(1..2);
        cx.notify();
    }

    pub fn set_fixture_mergeability_checks(&mut self, checks: Vec<MergeabilityCheck>, cx: &mut Context<Self>) {
        self.mergeability_checks = checks;
        self.overview_list.remeasure_items(1..2);
        cx.notify();
    }
}
