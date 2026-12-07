use gpui_kit::Task;

use crate::gitlab::{Project, ProjectPermissions};
use crate::nav::Screen;
use crate::prefs::{SavedNavTarget, SavedTab};

use super::nav_history::{NavEntry, NavHistory, NavTarget};
use super::state_types::{ScreenCommand, ScreenContextSummary};

pub const MAX_CLOSED_TABS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u64);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TabCounts {
    pub open_issues: Option<u32>,
    pub open_mrs: Option<u32>,
    pub live_pipelines: usize,
}

pub struct TabRecord {
    pub id: TabId,
    pub project: Option<Project>,
    pub pending_restore: Option<SavedTab>,
    pub active_group_path: Option<String>,
    pub project_permissions: ProjectPermissions,
    pub active_ref: Option<String>,
    pub screen: Screen,
    pub history: NavHistory,
    pub project_epoch: u64,
    pub busy: bool,
    pub counts: TabCounts,
    pub summary: ScreenContextSummary,
    pub pending_screen_cmd: Option<(Screen, ScreenCommand)>,
    pub last_accessed_seq: u64,
    pub(super) counts_task: Option<Task<()>>,
    pub(super) restore_task: Option<Task<()>>,
}

#[derive(Clone, Debug)]
pub struct ClosedTabSnapshot {
    pub project: Option<Project>,
    pub saved: SavedTab,
    pub screen: Screen,
    pub active_ref: Option<String>,
    pub active_group_path: Option<String>,
    pub history: NavHistory,
}

impl TabRecord {
    pub fn new_launcher(id: TabId, access_seq: u64) -> Self {
        Self {
            id,
            project: None,
            pending_restore: None,
            active_group_path: None,
            project_permissions: ProjectPermissions::unknown(),
            active_ref: None,
            screen: Screen::Projects,
            history: NavHistory::new(NavEntry::screen(None, Screen::Projects)),
            project_epoch: 1,
            busy: false,
            counts: TabCounts::default(),
            summary: ScreenContextSummary::default(),
            pending_screen_cmd: None,
            last_accessed_seq: access_seq,
            counts_task: None,
            restore_task: None,
        }
    }

    pub fn from_pending_restore(id: TabId, saved: SavedTab, access_seq: u64) -> Self {
        let screen = Screen::from_key(&saved.screen).unwrap_or(Screen::ProjectOverview);
        let active_ref = saved.active_ref.clone().filter(|s| !s.is_empty());
        let target = saved.target.as_ref().map(saved_to_nav_target).unwrap_or(NavTarget::Screen);
        let active_group_path = match &target {
            NavTarget::Group { full_path } => full_path.clone(),
            _ => None,
        };
        let entry = NavEntry { project_id: Some(saved.project_id), screen, target };
        Self {
            id,
            pending_restore: Some(saved),
            active_group_path,
            active_ref,
            screen,
            history: NavHistory::new(entry),
            ..Self::new_launcher(id, access_seq)
        }
    }

    pub fn is_blank_launcher(&self) -> bool {
        self.project.is_none() && self.pending_restore.is_none()
    }

    pub fn project_id(&self) -> Option<u64> {
        self.project
            .as_ref()
            .map(|p| p.id)
            .or_else(|| self.pending_restore.as_ref().map(|s| s.project_id))
    }

    pub fn title(&self) -> String {
        if let Some(p) = &self.project {
            p.name.clone()
        } else if let Some(s) = &self.pending_restore {
            s.project_name.clone()
        } else {
            "New Tab".into()
        }
    }

    pub fn tooltip_text(&self) -> String {
        if let Some(p) = &self.project {
            format!("{} · {}", p.path_with_namespace, self.screen.label())
        } else if let Some(s) = &self.pending_restore {
            format!("{} · Restoring…", s.project_path)
        } else {
            "New Tab · Projects".into()
        }
    }

    pub fn current_ref_or_default(&self) -> String {
        self.active_ref
            .clone()
            .or_else(|| self.project.as_ref().and_then(|p| p.default_branch.clone()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "main".into())
    }

    pub fn to_saved_tab(&self) -> Option<SavedTab> {
        if let Some(project) = &self.project {
            Some(SavedTab {
                project_id: project.id,
                project_path: project.path_with_namespace.clone(),
                project_name: project.name.clone(),
                screen: self.screen.key().to_string(),
                active_ref: self.active_ref.clone(),
                target: Some(nav_to_saved_target(&self.history.current().target)),
            })
        } else {
            self.pending_restore.clone()
        }
    }

    pub fn to_closed_snapshot(&self) -> Option<ClosedTabSnapshot> {
        let saved = self.to_saved_tab()?;
        Some(ClosedTabSnapshot {
            project: self.project.clone(),
            saved,
            screen: self.screen,
            active_ref: self.active_ref.clone(),
            active_group_path: self.active_group_path.clone(),
            history: self.history.clone(),
        })
    }
}

pub fn nav_to_saved_target(target: &NavTarget) -> SavedNavTarget {
    match target {
        NavTarget::Screen => SavedNavTarget::Screen,
        NavTarget::OverviewDir { git_ref, path } => SavedNavTarget::OverviewDir { git_ref: git_ref.clone(), path: path.clone() },
        NavTarget::RepoFile { git_ref, path, blob_sha, line } => SavedNavTarget::RepoFile { git_ref: git_ref.clone(), path: path.clone(), blob_sha: blob_sha.clone(), line: *line },
        NavTarget::Commits { git_ref, path } => SavedNavTarget::Commits { git_ref: git_ref.clone(), path: path.clone() },
        NavTarget::Pipeline { pipeline_id } => SavedNavTarget::Pipeline { pipeline_id: *pipeline_id },
        NavTarget::MrDetail { iid } => SavedNavTarget::MrDetail { iid: *iid },
        NavTarget::IssueDetail { iid } => SavedNavTarget::IssueDetail { iid: *iid },
        NavTarget::Group { full_path } => SavedNavTarget::Group { full_path: full_path.clone() },
    }
}

pub fn saved_to_nav_target(target: &SavedNavTarget) -> NavTarget {
    match target {
        SavedNavTarget::Screen => NavTarget::Screen,
        SavedNavTarget::OverviewDir { git_ref, path } => NavTarget::OverviewDir { git_ref: git_ref.clone(), path: path.clone() },
        SavedNavTarget::RepoFile { git_ref, path, blob_sha, line } => NavTarget::RepoFile { git_ref: git_ref.clone(), path: path.clone(), blob_sha: blob_sha.clone(), line: *line },
        SavedNavTarget::Commits { git_ref, path } => NavTarget::Commits { git_ref: git_ref.clone(), path: path.clone() },
        SavedNavTarget::Pipeline { pipeline_id } => NavTarget::Pipeline { pipeline_id: *pipeline_id },
        SavedNavTarget::MrDetail { iid } => NavTarget::MrDetail { iid: *iid },
        SavedNavTarget::IssueDetail { iid } => NavTarget::IssueDetail { iid: *iid },
        SavedNavTarget::Group { full_path } => NavTarget::Group { full_path: full_path.clone() },
    }
}

pub fn replay_command_for_target(project_id: u64, screen: Screen, target: &NavTarget) -> Option<ScreenCommand> {
    match target {
        NavTarget::Screen => (screen == Screen::MergeRequests).then_some(ScreenCommand::ShowMrList),
        NavTarget::OverviewDir { git_ref, path } => Some(ScreenCommand::OpenOverviewRef { git_ref: git_ref.clone(), path: path.clone() }),
        NavTarget::RepoFile { git_ref, path, blob_sha, line } => Some(ScreenCommand::OpenRepoFile { project_id, git_ref: git_ref.clone(), path: path.clone(), blob_sha: blob_sha.clone(), line: *line }),
        NavTarget::Commits { git_ref, path } => Some(ScreenCommand::OpenCommitHistory { git_ref: git_ref.clone(), path: path.clone(), select_sha: None }),
        NavTarget::Pipeline { pipeline_id } => Some(ScreenCommand::OpenPipeline { pipeline_id: *pipeline_id }),
        NavTarget::MrDetail { iid } => Some(ScreenCommand::OpenMr { project_id, iid: *iid }),
        NavTarget::IssueDetail { iid } => Some(ScreenCommand::OpenIssue { project_id, iid: *iid }),
        NavTarget::Group { full_path } => Some(ScreenCommand::OpenGroup { full_path: full_path.clone() }),
    }
}
