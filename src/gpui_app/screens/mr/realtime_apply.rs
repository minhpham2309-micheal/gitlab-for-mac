use std::collections::{HashMap, HashSet};

use gpui_kit::Context;

use crate::gitlab::{
    BridgeJob, Discussion, Job, MergeRequest, MrApprovals, MrMergeabilitySnapshot, Pipeline,
    PipelineTestSummary, RawDiff, RepoCommit,
};

use super::super::super::diff_hl::parse_raw_diffs_individually;
use super::detail_loader::apply_mergeability_snapshot_live;
use super::MergeRequestsView;

pub(super) struct LiveDetailPayload {
    pub(super) detail: Option<MergeRequest>,
    pub(super) checks: Option<MrMergeabilitySnapshot>,
    pub(super) approvals: Option<MrApprovals>,
    pub(super) discussions: Option<Vec<Discussion>>,
    pub(super) diffs: Option<Vec<RawDiff>>,
    pub(super) commits: Option<Vec<RepoCommit>>,
    pub(super) pipelines: Option<Vec<Pipeline>>,
    pub(super) jobs: Option<Vec<Job>>,
    pub(super) bridges: Option<Vec<BridgeJob>>,
    pub(super) test_summary: Option<Option<PipelineTestSummary>>,
}

fn discussions_equal(a: &[Discussion], b: &[Discussion]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(da, db)| {
            da.id == db.id
                && da.notes.len() == db.notes.len()
                && da.notes.iter().zip(&db.notes).all(|(na, nb)| {
                    na.id == nb.id
                        && na.body == nb.body
                        && na.resolved == nb.resolved
                        && na.resolvable == nb.resolvable
                })
        })
}

fn diffs_equal(a: &[RawDiff], b: &[RawDiff]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.new_path == y.new_path && x.old_path == y.old_path && x.diff == y.diff)
}

impl MergeRequestsView {
    pub(super) fn apply_live_detail(
        &mut self,
        iid: u64,
        payload: LiveDetailPayload,
        cx: &mut Context<Self>,
    ) {
        let old_diff_refs = self.selected.as_ref().and_then(|m| m.diff_refs.clone());
        let defer_diff = self.inline_target.is_some();

        if let Some(mut fresh) = payload.detail {
            // Preserve user-toggled remove_source_branch / squash_commits checkboxes!
            apply_mergeability_snapshot_live(&mut fresh, &mut self.mergeability_checks, payload.checks);
            // Keep diff_refs synchronized with displayed raw_diffs while inline composer is open.
            if (defer_diff || self.diff_reload_pending)
                && old_diff_refs.is_some()
                && fresh.diff_refs != old_diff_refs
            {
                if defer_diff {
                    self.diff_reload_pending = true;
                    fresh.diff_refs = old_diff_refs.clone();
                } else if payload.diffs.is_none() {
                    fresh.diff_refs = old_diff_refs.clone();
                }
            }
            let latest_pipe = fresh
                .head_pipeline
                .clone()
                .or_else(|| payload.pipelines.as_ref().and_then(|ps| ps.first().cloned()));
            if let Some(hp) = latest_pipe
                && let Some(row) = self.mrs.iter_mut().find(|m| m.iid == iid)
            {
                row.head_pipeline = Some(hp);
            }
            self.selected = Some(fresh);
            self.overview_list.remeasure_items(0..2);
        }

        if let Some(appr) = payload.approvals {
            self.approvals = Some(appr);
            self.overview_list.remeasure_items(1..2);
        }

        if let Some(fresh_disc) = payload.discussions {
            self.discussions_error = None;
            if !discussions_equal(&self.discussions, &fresh_disc) {
                self.discussions = fresh_disc;
                self.update_activity_cache_live();
            }
        }

        if let Some(commits) = payload.commits {
            self.commits = commits;
        }
        if let Some(raw) = payload.diffs {
            if !diffs_equal(&self.raw_diffs, &raw) {
                if defer_diff {
                    self.diff_reload_pending = true;
                    if let Some(sel) = self.selected.as_mut() && old_diff_refs.is_some() {
                        sel.diff_refs = old_diff_refs;
                    }
                } else {
                    let prev_by_path: HashMap<&str, &str> = self
                        .raw_diffs
                        .iter()
                        .map(|d| (d.new_path.as_str(), d.diff.as_str()))
                        .collect();
                    let unchanged: HashSet<String> = raw
                        .iter()
                        .filter(|d| prev_by_path.get(d.new_path.as_str()) == Some(&d.diff.as_str()))
                        .map(|d| d.new_path.clone())
                        .collect();
                    self.viewed_files.retain(|p| unchanged.contains(p));
                    let parsed = parse_raw_diffs_individually(&raw);
                    self.raw_diffs = raw;
                    self.fallback_notices = parsed.fallback_notices;
                    self.has_truncated = parsed.has_truncated;
                    self.diff_reload_pending = false;
                    self.diff_state.update(cx, |ds, cx| ds.set_files(parsed.files, cx));
                }
            } else if !defer_diff {
                self.diff_reload_pending = false;
            }
        }

        if let Some(pipes) = payload.pipelines {
            if let Some(first) = pipes.first().cloned() {
                if let Some(sel) = self.selected.as_mut() && sel.head_pipeline.is_none() {
                    sel.head_pipeline = Some(first.clone());
                }
                if let Some(row) = self.mrs.iter_mut().find(|m| m.iid == iid) {
                    row.head_pipeline = Some(first);
                }
            }
            self.mr_pipelines = pipes;
        }
        if let Some(jobs) = payload.jobs {
            self.head_pipeline_jobs = jobs;
            self.head_pipeline_bridges = payload.bridges.unwrap_or_default();
            if let Some(ts) = payload.test_summary {
                self.test_summary = ts;
            }
            self.rebuild_stage_cache();
        }

        self.sync_summary(cx);
        self.sync_mr_realtime(cx);
        cx.notify();
    }
}
