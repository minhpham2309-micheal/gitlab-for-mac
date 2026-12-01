use std::collections::HashSet;
use std::sync::Arc;

use gpui_kit::Context;

use crate::config::HostAuth;
use crate::gitlab::{GitLabError, Project};
use crate::prefs::{host_session_key, SavedHostTabs, SavedTab, MAX_CONCURRENT_RESTORES};
use crate::runtime::spawn_tokio;

use super::nav_history::{NavEntry, NavTarget};
use super::state::AppState;
use super::state_types::AppEvent;
use super::tabs::{replay_command_for_target, saved_to_nav_target, TabId, TabRecord};

impl AppState {
    fn current_owner_username(&self) -> Option<String> {
        self.current_user
            .as_ref()
            .map(|u| u.username.clone())
            .or_else(|| self.active_host.as_ref().and_then(|h| h.user.clone()))
    }

    pub(super) fn snapshot_active_host_tabs(&mut self) {
        let Some(host) = self.active_host.as_ref() else {
            return;
        };
        let key = host_session_key(host);
        let Some(owner) = self.current_owner_username() else {
            return;
        };
        let saved_tabs: Vec<SavedTab> = self.tabs.iter().filter_map(TabRecord::to_saved_tab).collect();
        if saved_tabs.is_empty() {
            if self
                .prefs
                .host_tabs
                .get(&key)
                .is_some_and(|existing| existing.matches_owner(Some(&owner)))
            {
                self.prefs.host_tabs.remove(&key);
            }
            return;
        }
        let mut entry = SavedHostTabs {
            owner_user: Some(owner),
            tabs: saved_tabs,
            active_project_id: self.active_tab().project_id(),
        };
        entry.sanitize();
        if entry.tabs.is_empty() {
            self.prefs.host_tabs.remove(&key);
        } else {
            self.prefs.host_tabs.insert(key, entry);
        }
    }

    pub(super) fn delete_saved_host_tabs_for_hostname(&mut self, hostname: &str) {
        let mut keys = HashSet::new();
        keys.insert(hostname.trim().trim_end_matches('/').to_ascii_lowercase());
        for host in self
            .active_host
            .iter()
            .chain(self.hosts.iter())
            .chain(self.auth.saved_hosts.iter())
        {
            if host.hostname == hostname {
                keys.insert(host_session_key(host));
            }
        }
        for key in keys {
            self.prefs.host_tabs.remove(&key);
        }
    }

    pub(super) fn restore_host_tabs_for(&mut self, host: &HostAuth, _cx: &mut Context<Self>) -> bool {
        let key = host_session_key(host);
        let owner = self.current_owner_username().or_else(|| host.user.clone());
        let Some(mut saved) = self.prefs.host_tabs.get(&key).cloned() else {
            return false;
        };
        if !saved.matches_owner(owner.as_deref()) {
            return false;
        }
        saved.sanitize();
        if saved.tabs.is_empty() {
            return false;
        }
        let mut restored = Vec::with_capacity(saved.tabs.len());
        let mut active_id = None;
        for tab_saved in saved.tabs {
            let id = self.alloc_tab_id();
            let seq = self.next_access_seq();
            if saved.active_project_id == Some(tab_saved.project_id) {
                active_id = Some(id);
            }
            restored.push(TabRecord::from_pending_restore(id, tab_saved, seq));
        }
        let active = active_id.unwrap_or(restored[0].id);
        let active_seq = self.next_access_seq();
        if let Some(t) = restored.iter_mut().find(|t| t.id == active) {
            t.last_accessed_seq = active_seq;
        }
        self.tabs = restored;
        self.active_tab_id = active;
        self.reveal_nav();
        true
    }

    pub fn hydrate_restored_tabs_from_projects(&mut self, cx: &mut Context<Self>) {
        if self.tabs.len() == 1
            && self.tabs[0].is_blank_launcher()
            && self.current_user.is_some()
            && let Some(host) = self.active_host.clone()
            && self.restore_host_tabs_for(&host, cx)
        {
            cx.emit(AppEvent::TabsChanged);
        }

        let pending: Vec<(TabId, SavedTab)> = self
            .tabs
            .iter()
            .filter_map(|t| t.pending_restore.clone().map(|s| (t.id, s)))
            .collect();
        let mut missing = Vec::new();
        for (tab_id, saved) in pending {
            let found = self
                .projects
                .iter()
                .find(|p| {
                    p.id == saved.project_id
                        || (saved.project_id == 0 && p.path_with_namespace == saved.project_path)
                })
                .cloned();
            if let Some(project) = found {
                self.apply_hydrated_project(tab_id, project, cx);
            } else if !self.offline_mode && saved.project_id > 0 {
                missing.push((tab_id, saved.project_id));
            }
        }
        if missing.is_empty() {
            return;
        }
        let Some(client) = self.gitlab.clone() else {
            return;
        };
        let sem = Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT_RESTORES));
        let host_epoch = self.host_epoch;
        for (tab_id, project_id) in missing {
            let client = client.clone();
            let sem = sem.clone();
            let task = cx.spawn(async move |this, cx| {
                let res = spawn_tokio(async move {
                    let _permit = sem.acquire_owned().await.ok();
                    client.project(project_id).await
                })
                .await;
                let _ = this.update(cx, |state, cx| {
                    if state.host_epoch != host_epoch {
                        return;
                    }
                    match res {
                        Ok(Ok(project)) => state.apply_hydrated_project(tab_id, project, cx),
                        Ok(Err(GitLabError::Http { status: 403 | 404, .. })) => {
                            state.remove_tab_preserving_non_empty(tab_id, false, cx);
                        }
                        _ => {
                            if let Some(tab) = state.tab_mut(tab_id) {
                                tab.restore_task = None;
                            }
                        }
                    }
                });
            });
            if let Some(tab) = self.tab_mut(tab_id) {
                tab.restore_task = Some(task);
            }
        }
    }

    pub(super) fn apply_hydrated_project(
        &mut self,
        tab_id: TabId,
        project: Project,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tab_mut(tab_id) else {
            return;
        };
        let (pid, project_path) = (project.id, project.path_with_namespace.clone());
        let saved = tab.pending_restore.take();
        tab.restore_task = None;
        if tab.active_ref.is_none() {
            tab.active_ref = project.default_branch.clone().filter(|s| !s.is_empty());
        }
        tab.summary.active_web_url = Some(project.web_url.clone());
        tab.project = Some(project);
        tab.project_epoch = tab.project_epoch.wrapping_add(1);
        let target = saved
            .as_ref()
            .and_then(|s| s.target.as_ref())
            .map(saved_to_nav_target)
            .unwrap_or_else(|| tab.history.current().target.clone());
        if let NavTarget::Group { full_path } = &target {
            tab.active_group_path = full_path.clone();
        }
        let screen = tab.screen;
        let epoch = tab.project_epoch;
        tab.history.reset(NavEntry { project_id: Some(pid), screen, target: target.clone() });
        let replay = replay_command_for_target(pid, screen, &target);

        if tab_id == self.active_tab_id {
            self.prefs.project = Some(project_path);
            self.reveal_nav();
        }
        cx.emit(AppEvent::TabProjectChanged { tab_id, epoch });
        cx.emit(AppEvent::TabScreenChanged { tab_id, screen });
        cx.emit(AppEvent::TabsChanged);
        if let Some(cmd) = replay {
            self.dispatch_command_to_tab(tab_id, cmd, cx);
        }
        if tab_id == self.active_tab_id {
            self.refresh_tab_counts(tab_id, cx);
        }
        cx.notify();
    }
}
