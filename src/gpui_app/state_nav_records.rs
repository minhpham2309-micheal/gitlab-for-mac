use gpui_kit::Context;

use crate::nav::Screen;

use super::nav_history::{NavEntry, NavTarget};
use super::state::AppState;
use super::tabs::{TabId, TabRecord};

impl AppState {
    pub fn record_group_nav(&mut self, full_path: Option<String>, cx: &mut Context<Self>) {
        self.record_group_nav_for_tab(self.active_tab_id, full_path, cx);
    }

    pub fn record_group_nav_for_tab(
        &mut self,
        tab_id: TabId,
        full_path: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let normalized = full_path.map(|p| p.trim_matches('/').to_string()).filter(|p| !p.is_empty());
        let Some(project_id) = self.tab_mut(tab_id).map(|t| {
            t.active_group_path = normalized.clone();
            t.project_id()
        }) else {
            return;
        };
        let entry = NavEntry { project_id, screen: Screen::Groups, target: NavTarget::Group { full_path: normalized } };
        self.push_history_for_tab(tab_id, entry, cx);
        cx.notify();
    }

    pub fn record_mr_detail(&mut self, iid: u64, cx: &mut Context<Self>) {
        self.record_mr_detail_for_tab(self.active_tab_id, iid, cx);
    }

    pub fn record_mr_detail_for_tab(&mut self, tab_id: TabId, iid: u64, cx: &mut Context<Self>) {
        let project_id = self.tab(tab_id).and_then(TabRecord::project_id);
        let entry = NavEntry { project_id, screen: Screen::MergeRequests, target: NavTarget::MrDetail { iid } };
        self.push_history_for_tab(tab_id, entry, cx);
    }

    pub fn record_mr_list(&mut self, cx: &mut Context<Self>) {
        self.record_mr_list_for_tab(self.active_tab_id, cx);
    }

    pub fn record_mr_list_for_tab(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        let project_id = self.tab(tab_id).and_then(TabRecord::project_id);
        self.push_history_for_tab(tab_id, NavEntry::screen(project_id, Screen::MergeRequests), cx);
    }

    pub fn record_pipeline_for_tab(&mut self, tab_id: TabId, pipeline_id: u64, cx: &mut Context<Self>) {
        let project_id = self.tab(tab_id).and_then(TabRecord::project_id);
        let entry = NavEntry { project_id, screen: Screen::Pipelines, target: NavTarget::Pipeline { pipeline_id } };
        self.push_history_for_tab(tab_id, entry, cx);
    }

    pub fn record_issue_detail_for_tab(&mut self, tab_id: TabId, iid: u64, cx: &mut Context<Self>) {
        let project_id = self.tab(tab_id).and_then(TabRecord::project_id);
        let entry = NavEntry { project_id, screen: Screen::Issues, target: NavTarget::IssueDetail { iid } };
        self.push_history_for_tab(tab_id, entry, cx);
    }

    pub fn record_overview_dir(&mut self, git_ref: String, path: String, cx: &mut Context<Self>) {
        self.record_overview_dir_for_tab(self.active_tab_id, git_ref, path, cx);
    }

    pub fn record_overview_dir_for_tab(
        &mut self,
        tab_id: TabId,
        git_ref: String,
        path: String,
        cx: &mut Context<Self>,
    ) {
        self.set_active_ref_for_tab(tab_id, git_ref.clone());
        let project_id = self.tab(tab_id).and_then(TabRecord::project_id);
        let entry = NavEntry {
            project_id,
            screen: Screen::ProjectOverview,
            target: NavTarget::OverviewDir { git_ref, path },
        };
        self.push_history_for_tab(tab_id, entry, cx);
    }

    pub fn record_repo_file(
        &mut self,
        git_ref: Option<String>,
        path: String,
        blob_sha: Option<String>,
        line: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        self.record_repo_file_for_tab(self.active_tab_id, git_ref, path, blob_sha, line, cx);
    }

    pub fn record_repo_file_for_tab(
        &mut self,
        tab_id: TabId,
        git_ref: Option<String>,
        path: String,
        blob_sha: Option<String>,
        line: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        let Some(project_id) = self.tab(tab_id).and_then(TabRecord::project_id) else {
            return;
        };
        let entry = NavEntry {
            project_id: Some(project_id),
            screen: Screen::Repository,
            target: NavTarget::RepoFile { git_ref, path, blob_sha, line },
        };
        self.push_history_for_tab(tab_id, entry, cx);
    }
}
