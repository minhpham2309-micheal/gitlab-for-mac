use std::time::Duration;

use gpui_kit::Context;

use super::repo_cache::RepoCache;
use super::state::AppState;
use super::state_types::AppEvent;
use super::tabs::TabId;

pub const SWR_REVALIDATE_AGE: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProjectInvalidation {
    pub repo: bool,
    pub pipelines: bool,
    pub mrs: bool,
    pub issues: bool,
    pub todos: bool,
    pub releases: bool,
    pub schedules: bool,
    pub runners: bool,
    pub manage_activity: bool,
    pub manage_members: bool,
    pub manage_labels: bool,
}

impl ProjectInvalidation {
    pub const AFTER_MR_MERGE: Self = Self { repo: true, pipelines: true, mrs: true, todos: true, manage_activity: true, ..Self::NONE };
    pub const AFTER_MR_REBASE: Self = Self { pipelines: true, mrs: true, ..Self::NONE };
    pub const AFTER_MR_MUTATION: Self = Self { mrs: true, todos: true, manage_activity: true, ..Self::NONE };
    pub const AFTER_PIPELINE_ACTION: Self = Self { pipelines: true, ..Self::NONE };
    pub const AFTER_ISSUE_MUTATION: Self = Self { issues: true, todos: true, manage_activity: true, ..Self::NONE };
    pub const AFTER_SCHEDULE_PLAY: Self = Self { pipelines: true, schedules: true, ..Self::NONE };
    pub const AFTER_TODO_MUTATION: Self = Self { todos: true, ..Self::NONE };
    pub const AFTER_STAR_TOGGLE: Self = Self { repo: true, ..Self::NONE };
    pub const AFTER_TAG_MUTATION: Self = Self { repo: true, pipelines: true, manage_activity: true, ..Self::NONE };
    pub const AFTER_MEMBER_MUTATION: Self = Self { manage_members: true, manage_activity: true, ..Self::NONE };
    pub const AFTER_LABEL_MUTATION: Self = Self { manage_labels: true, manage_activity: true, mrs: true, issues: true, ..Self::NONE };
    pub const NONE: Self = Self {
        repo: false,
        pipelines: false,
        mrs: false,
        issues: false,
        todos: false,
        releases: false,
        schedules: false,
        runners: false,
        manage_activity: false,
        manage_members: false,
        manage_labels: false,
    };
}

impl AppState {
    /// Broadcasts a domain-scoped invalidation for one project across all open tabs on the active host.
    /// Mutable `RepoCache` entries (trees, file indexes, project meta) are evicted immediately when
    /// `scope.repo || scope.releases`, while content-addressed immutable Git blobs stay cached.
    pub fn notify_project_changed(
        &mut self,
        project_id: u64,
        scope: ProjectInvalidation,
        cx: &mut Context<Self>,
    ) {
        if (scope.repo || scope.releases)
            && let Some(client) = self.gitlab.as_ref()
            && let Some(cache) = cx.try_global::<RepoCache>().cloned()
        {
            let origin = client.origin().ascii_serialization();
            cache.invalidate_project(&origin, project_id);
        }

        if scope.todos {
            self.refresh_todos_count(cx);
        }

        if scope.mrs || scope.issues || scope.manage_members {
            let matching_tabs: Vec<TabId> = self
                .tabs
                .iter()
                .filter(|t| t.project_id() == Some(project_id))
                .map(|t| t.id)
                .collect();
            for tab_id in matching_tabs {
                self.refresh_tab_counts(tab_id, cx);
            }
        }

        cx.emit(AppEvent::ProjectInvalidated {
            host_epoch: self.host_epoch,
            project_id,
            scope,
        });
    }

    /// Broadcasts a global To-Do invalidation (e.g. marking todos done from the Todos screen).
    pub fn notify_todos_changed(&mut self, cx: &mut Context<Self>) {
        self.refresh_todos_count(cx);
        cx.emit(AppEvent::ProjectInvalidated {
            host_epoch: self.host_epoch,
            project_id: 0,
            scope: ProjectInvalidation::AFTER_TODO_MUTATION,
        });
    }

    /// Cleans up permissions, caches, project list, and active tab navigation after leaving a project.
    pub fn finish_leave_project(&mut self, tab_id: TabId, project_id: u64, cx: &mut Context<Self>) {
        if let Some(client) = self.gitlab.as_ref()
            && let Some(cache) = cx.try_global::<RepoCache>().cloned()
        {
            let origin = client.origin().ascii_serialization();
            cache.invalidate_project(&origin, project_id);
        }
        let matching: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|t| t.project_id() == Some(project_id))
            .map(|t| t.id)
            .collect();
        for tid in matching {
            self.set_project_permissions_for_tab(tid, crate::gitlab::ProjectPermissions::unknown(), cx);
            if let Some(tab) = self.tab_mut(tid) {
                tab.project = None;
                tab.active_ref = None;
                tab.pending_restore = None;
                tab.pending_screen_cmd = None;
                tab.counts = super::tabs::TabCounts::default();
                tab.summary = super::state_types::ScreenContextSummary::default();
                tab.project_epoch = tab.project_epoch.wrapping_add(1);
                tab.screen = crate::nav::Screen::Projects;
                tab.history.reset(super::nav_history::NavEntry::screen(None, crate::nav::Screen::Projects));
                let ep = tab.project_epoch;
                cx.emit(AppEvent::TabProjectChanged { tab_id: tid, epoch: ep });
                cx.emit(AppEvent::TabScreenChanged { tab_id: tid, screen: crate::nav::Screen::Projects });
            }
        }
        self.projects.retain(|p| p.id != project_id);
        if self.active_tab_id == tab_id {
            self.prefs.project = None;
        }
        self.snapshot_active_host_tabs();
        self.save_prefs();
        self.refresh_host_data(cx);
        cx.emit(AppEvent::TabsChanged);
        cx.notify();
    }
}
