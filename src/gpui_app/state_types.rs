use crate::nav::Screen;

use super::state_invalidation::ProjectInvalidation;
use super::tabs::TabId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenCommand {
    Refresh,
    ToggleFollowLog,
    FocusLogSearch,
    ClearLogSearch,
    LogFindNext,
    LogFindPrev,
    CopyFullLog,
    RunPipeline,
    RetryPipeline,
    CancelPipeline,
    RetryJob,
    CancelJob,
    PlayJob,
    DownloadArtifacts,
    ApproveMr,
    MergeMr,
    CloseMr,
    OpenMr { project_id: u64, iid: u64 },
    ShowMrList,
    OpenIssue { project_id: u64, iid: u64 },
    OpenRepoFile {
        project_id: u64,
        git_ref: Option<String>,
        path: String,
        blob_sha: Option<String>,
        line: Option<u32>,
    },
    OpenCommitHistory {
        git_ref: Option<String>,
        path: Option<String>,
        select_sha: Option<String>,
    },
    OpenOverviewRef {
        git_ref: String,
        path: String,
    },
    OpenFindFile,
    OpenPipeline { pipeline_id: u64 },
    OpenGroup { full_path: Option<String> },
    NewTag { from_ref: Option<String> },
    ShowTagsList,
    ShowLabelsList,
    NewLabel,
}

impl ScreenCommand {
    /// Returns the target screen ONLY for safe navigation or dialog-opening commands
    /// that may be staged for lazy per-tab view mounts. Destructive/mutating commands
    /// MUST return `None` so they can never execute after a delayed mount or tab switch.
    pub fn queueable_target_screen(&self) -> Option<Screen> {
        match self {
            Self::OpenMr { .. } | Self::ShowMrList => Some(Screen::MergeRequests),
            Self::OpenIssue { .. } => Some(Screen::Issues),
            Self::OpenRepoFile { .. } => Some(Screen::Repository),
            Self::OpenCommitHistory { .. } => Some(Screen::Commits),
            Self::OpenOverviewRef { .. } => Some(Screen::ProjectOverview),
            Self::OpenPipeline { .. } | Self::RunPipeline => Some(Screen::Pipelines),
            Self::OpenGroup { .. } => Some(Screen::Groups),
            Self::NewTag { .. } | Self::ShowTagsList => Some(Screen::Tags),
            Self::ShowLabelsList | Self::NewLabel => Some(Screen::Labels),
            Self::Refresh
            | Self::ToggleFollowLog
            | Self::FocusLogSearch
            | Self::ClearLogSearch
            | Self::LogFindNext
            | Self::LogFindPrev
            | Self::CopyFullLog
            | Self::RetryPipeline
            | Self::CancelPipeline
            | Self::RetryJob
            | Self::CancelJob
            | Self::PlayJob
            | Self::DownloadArtifacts
            | Self::ApproveMr
            | Self::MergeMr
            | Self::CloseMr
            | Self::OpenFindFile => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    HostChanged { epoch: u64 },
    RealtimeChanged,
    ProjectInvalidated { host_epoch: u64, project_id: u64, scope: ProjectInvalidation },
    PrefsChanged,
    TabsChanged,
    TabActiveChanged { tab_id: TabId, active: bool },
    TabProjectChanged { tab_id: TabId, epoch: u64 },
    TabPermissionsChanged { tab_id: TabId },
    TabScreenChanged { tab_id: TabId, screen: Screen },
    TabCommand { tab_id: TabId, cmd: ScreenCommand },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabelFormBreadcrumb {
    New,
    Edit(String),
}

#[derive(Debug, Clone, Default)]
pub struct ScreenContextSummary {
    pub can_review_mr: bool,
    pub can_approve_mr: bool,
    pub can_merge_mr: bool,
    pub can_close_mr: bool,
    pub active_mr_iid: Option<u64>,
    pub active_mr_label: Option<String>,
    pub active_pipeline_id: Option<u64>,
    pub active_pipeline_live: bool,
    pub active_pipeline_label: Option<String>,
    pub active_job_id: Option<u64>,
    pub active_job_manual: bool,
    pub active_job_label: Option<String>,
    pub active_web_url: Option<String>,
    pub has_active_job: bool,
    pub following_log: bool,
    pub creating_tag: bool,
    pub label_form_mode: Option<LabelFormBreadcrumb>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpui_app::nav_history::NavTarget;
    use crate::gpui_app::tabs::{nav_to_saved_target, saved_to_nav_target, TabId, TabRecord};
    use crate::prefs::{SavedNavTarget, SavedTab};

    #[test]
    fn queueable_target_screen_blocks_destructive_commands() {
        assert_eq!(ScreenCommand::OpenMr { project_id: 1, iid: 2 }.queueable_target_screen(), Some(Screen::MergeRequests));
        assert_eq!(ScreenCommand::ShowMrList.queueable_target_screen(), Some(Screen::MergeRequests));
        assert_eq!(ScreenCommand::RunPipeline.queueable_target_screen(), Some(Screen::Pipelines));
        assert_eq!(ScreenCommand::NewTag { from_ref: None }.queueable_target_screen(), Some(Screen::Tags));
        assert_eq!(ScreenCommand::ShowTagsList.queueable_target_screen(), Some(Screen::Tags));
        assert_eq!(ScreenCommand::ShowLabelsList.queueable_target_screen(), Some(Screen::Labels));
        assert_eq!(ScreenCommand::NewLabel.queueable_target_screen(), Some(Screen::Labels));
        for cmd in [
            ScreenCommand::MergeMr,
            ScreenCommand::CloseMr,
            ScreenCommand::ApproveMr,
            ScreenCommand::CancelPipeline,
            ScreenCommand::RetryPipeline,
            ScreenCommand::PlayJob,
            ScreenCommand::CancelJob,
            ScreenCommand::RetryJob,
            ScreenCommand::Refresh,
        ] {
            assert_eq!(cmd.queueable_target_screen(), None, "{cmd:?}");
        }
    }

    #[test]
    fn pending_restore_tab_preserves_saved_snapshot_before_hydration() {
        let saved = SavedTab {
            project_id: 77,
            project_path: "acme/api".into(),
            project_name: "api".into(),
            screen: "issues".into(),
            active_ref: Some("develop".into()),
            target: Some(SavedNavTarget::IssueDetail { iid: 12 }),
        };
        let tab = TabRecord::from_pending_restore(TabId(3), saved.clone(), 5);
        assert!(!tab.is_blank_launcher());
        assert_eq!(tab.project_id(), Some(77));
        assert_eq!(tab.to_saved_tab(), Some(saved));
        let roundtrip = saved_to_nav_target(&nav_to_saved_target(&NavTarget::IssueDetail { iid: 12 }));
        assert_eq!(roundtrip, NavTarget::IssueDetail { iid: 12 });
    }
}
