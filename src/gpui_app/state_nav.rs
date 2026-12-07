use gpui_kit::Context;

use crate::gitlab::Project;
use crate::nav::Screen;

use super::nav_history::{NavEntry, NavTarget};
use super::state::AppState;
use super::state_types::{AppEvent, ScreenCommand};
use super::tabs::{replay_command_for_target, TabId};

impl AppState {
    pub fn toggle_pinned(&mut self, cx: &mut Context<Self>) {
        self.pinned_open = !self.pinned_open;
        cx.notify();
    }

    pub fn set_active_ref(&mut self, git_ref: String) {
        self.set_active_ref_for_tab(self.active_tab_id, git_ref);
    }

    pub fn can_go_back(&self) -> bool {
        self.active_tab().history.can_go_back()
    }

    pub fn can_go_forward(&self) -> bool {
        self.active_tab().history.can_go_forward()
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(entry) = self.active_tab_mut().history.go_back() {
            self.apply_nav_entry(entry, cx);
        }
    }

    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(entry) = self.active_tab_mut().history.go_forward() {
            self.apply_nav_entry(entry, cx);
        }
    }

    pub(super) fn push_history_for_tab(&mut self, tab_id: TabId, entry: NavEntry, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab_mut(tab_id)
            && tab.history.push(entry)
        {
            self.snapshot_active_host_tabs();
            self.save_prefs();
            cx.notify();
        }
    }

    fn switch_screen_no_history(&mut self, screen: Screen, cx: &mut Context<Self>) {
        let tab_id = self.active_tab_id;
        if self.active_tab().screen != screen {
            {
                let tab = self.active_tab_mut();
                tab.screen = screen;
                tab.pending_screen_cmd = None;
            }
            self.reveal_nav();
            self.snapshot_active_host_tabs();
            self.save_prefs();
            cx.emit(AppEvent::TabScreenChanged { tab_id, screen });
            cx.notify();
        }
    }

    fn open_with_entry(&mut self, entry: NavEntry, cmd: ScreenCommand, cx: &mut Context<Self>) {
        let tab_id = self.active_tab_id;
        let screen = entry.screen;
        if self.active_tab().screen != screen {
            self.active_tab_mut().history.push(entry);
            self.switch_screen_no_history(screen, cx);
        } else {
            self.push_history_for_tab(tab_id, entry, cx);
        }
        self.dispatch_command_to_tab(tab_id, cmd, cx);
    }

    pub fn select_project(&mut self, project: Project, cx: &mut Context<Self>) {
        self.open_or_focus_project(project, Screen::ProjectOverview, false, None, cx);
    }

    pub fn select_project_on_screen(&mut self, project: Project, screen: Screen, cx: &mut Context<Self>) {
        self.open_or_focus_project(project, screen, true, None, cx);
    }

    pub fn set_screen(&mut self, screen: Screen, cx: &mut Context<Self>) {
        let tab_id = self.active_tab_id;
        let cur_screen = self.active_tab().screen;
        if cur_screen != screen {
            let project_id = self.active_tab().project_id();
            let target = if screen == Screen::ProjectOverview && project_id.is_some() {
                NavTarget::OverviewDir {
                    git_ref: self.active_tab().current_ref_or_default(),
                    path: self.active_tab().history.last_overview_path(project_id),
                }
            } else {
                NavTarget::Screen
            };
            self.active_tab_mut().history.push(NavEntry { project_id, screen, target });
            self.switch_screen_no_history(screen, cx);
        } else if screen == Screen::MergeRequests
            && matches!(self.active_tab().history.current().target, NavTarget::MrDetail { .. })
        {
            self.record_mr_list(cx);
            self.dispatch_command_to_tab(tab_id, ScreenCommand::ShowMrList, cx);
        } else if screen == Screen::Groups && self.active_tab().active_group_path.is_some() {
            self.open_group(None, cx);
        } else if screen == Screen::Tags && self.active_tab().summary.creating_tag {
            self.dispatch_command_to_tab(tab_id, ScreenCommand::ShowTagsList, cx);
        } else if screen == Screen::Labels && self.active_tab().summary.label_form_mode.is_some() {
            self.dispatch_command_to_tab(tab_id, ScreenCommand::ShowLabelsList, cx);
        }
    }

    pub fn open_new_tag(&mut self, from_ref: Option<String>, cx: &mut Context<Self>) {
        self.set_screen(Screen::Tags, cx);
        self.dispatch_command(ScreenCommand::NewTag { from_ref }, cx);
    }

    pub fn open_group(&mut self, full_path: Option<String>, cx: &mut Context<Self>) {
        let normalized = full_path.map(|p| p.trim_matches('/').to_string()).filter(|p| !p.is_empty());
        self.active_tab_mut().active_group_path = normalized.clone();
        let entry = NavEntry {
            project_id: self.active_tab().project_id(),
            screen: Screen::Groups,
            target: NavTarget::Group { full_path: normalized.clone() },
        };
        self.open_with_entry(entry, ScreenCommand::OpenGroup { full_path: normalized }, cx);
    }

    pub fn open_repo_file(
        &mut self,
        project_id: u64,
        git_ref: Option<String>,
        path: String,
        blob_sha: Option<String>,
        line: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        if let Some(r) = git_ref.as_ref().filter(|s| !s.is_empty()) {
            self.set_active_ref(r.clone());
        }
        let entry = NavEntry {
            project_id: Some(project_id),
            screen: Screen::Repository,
            target: NavTarget::RepoFile { git_ref: git_ref.clone(), path: path.clone(), blob_sha: blob_sha.clone(), line },
        };
        let cmd = ScreenCommand::OpenRepoFile { project_id, git_ref, path, blob_sha, line };
        self.open_with_entry(entry, cmd, cx);
    }

    pub fn open_commit_history(
        &mut self,
        git_ref: Option<String>,
        path: Option<String>,
        select_sha: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let entry = NavEntry {
            project_id: self.active_tab().project_id(),
            screen: Screen::Commits,
            target: NavTarget::Commits { git_ref: git_ref.clone(), path: path.clone() },
        };
        self.open_with_entry(
            entry,
            ScreenCommand::OpenCommitHistory { git_ref, path, select_sha },
            cx,
        );
    }

    pub fn open_mr(&mut self, project_id: u64, iid: u64, cx: &mut Context<Self>) {
        let entry = NavEntry {
            project_id: Some(project_id),
            screen: Screen::MergeRequests,
            target: NavTarget::MrDetail { iid },
        };
        self.open_with_entry(entry, ScreenCommand::OpenMr { project_id, iid }, cx);
    }

    pub fn open_issue(&mut self, project_id: u64, iid: u64, cx: &mut Context<Self>) {
        let entry = NavEntry {
            project_id: Some(project_id),
            screen: Screen::Issues,
            target: NavTarget::IssueDetail { iid },
        };
        self.open_with_entry(entry, ScreenCommand::OpenIssue { project_id, iid }, cx);
    }

    pub fn open_overview_ref(&mut self, git_ref: String, path: String, cx: &mut Context<Self>) {
        self.set_active_ref(git_ref.clone());
        let entry = NavEntry {
            project_id: self.active_tab().project_id(),
            screen: Screen::ProjectOverview,
            target: NavTarget::OverviewDir { git_ref: git_ref.clone(), path: path.clone() },
        };
        self.open_with_entry(entry, ScreenCommand::OpenOverviewRef { git_ref, path }, cx);
    }

    pub fn open_pipeline(&mut self, pipeline_id: u64, cx: &mut Context<Self>) {
        let entry = NavEntry {
            project_id: self.active_tab().project_id(),
            screen: Screen::Pipelines,
            target: NavTarget::Pipeline { pipeline_id },
        };
        self.open_with_entry(entry, ScreenCommand::OpenPipeline { pipeline_id }, cx);
    }

    fn apply_nav_entry(&mut self, entry: NavEntry, cx: &mut Context<Self>) {
        let tab_id = self.active_tab_id;
        if let Some(pid) = entry.project_id
            && self.active_tab().project_id() != Some(pid)
        {
            if let Some(proj) = self.projects.iter().find(|p| p.id == pid).cloned() {
                let cmd = replay_command_for_target(pid, entry.screen, &entry.target);
                self.open_or_focus_project(proj, entry.screen, true, cmd, cx);
            }
            return;
        }
        self.switch_screen_no_history(entry.screen, cx);
        let project_id = entry.project_id.or_else(|| self.active_tab().project_id());
        match &entry.target {
            NavTarget::OverviewDir { git_ref, .. } => self.set_active_ref_for_tab(tab_id, git_ref.clone()),
            NavTarget::RepoFile { git_ref: Some(r), .. } if !r.is_empty() => {
                self.set_active_ref_for_tab(tab_id, r.clone());
            }
            NavTarget::Group { full_path } => self.active_tab_mut().active_group_path = full_path.clone(),
            _ => {}
        }
        if let Some(cmd) = replay_command_for_target(project_id.unwrap_or(0), entry.screen, &entry.target) {
            self.dispatch_command_to_tab(tab_id, cmd, cx);
        }
        cx.notify();
    }
}
