use gpui_kit::Context;

use crate::gitlab::{Project, ProjectPermissions};
use crate::nav::Screen;

use super::nav_history::{NavEntry, NavTarget};
use super::state::AppState;
use super::state_types::{AppEvent, ScreenCommand, ScreenContextSummary};
use super::tabs::{TabCounts, TabId, TabRecord};

impl AppState {
    pub fn dispatch_command(&mut self, cmd: ScreenCommand, cx: &mut Context<Self>) {
        self.dispatch_command_to_tab(self.active_tab_id, cmd, cx);
    }

    pub fn dispatch_command_to_tab(
        &mut self,
        tab_id: TabId,
        cmd: ScreenCommand,
        cx: &mut Context<Self>,
    ) {
        if matches!(cmd, ScreenCommand::Refresh) { self.trigger_realtime_upgrade_probe(); }
        if let Some(screen) = cmd.queueable_target_screen()
            && let Some(tab) = self.tab_mut(tab_id)
        {
            tab.pending_screen_cmd = Some((screen, cmd.clone()));
        }
        cx.emit(AppEvent::TabCommand { tab_id, cmd });
    }

    pub fn stage_pending_command(&mut self, tab_id: TabId, cmd: ScreenCommand) {
        if let Some(screen) = cmd.queueable_target_screen()
            && let Some(tab) = self.tab_mut(tab_id)
        {
            tab.pending_screen_cmd = Some((screen, cmd));
        }
    }

    pub fn take_pending_command(&mut self, tab_id: TabId, screen: Screen) -> Option<ScreenCommand> {
        let tab = self.tab_mut(tab_id)?;
        if tab.pending_screen_cmd.as_ref().is_some_and(|(s, _)| *s == screen) {
            tab.pending_screen_cmd.take().map(|(_, cmd)| cmd)
        } else {
            None
        }
    }

    pub fn set_project_permissions_for_tab(
        &mut self,
        tab_id: TabId,
        perms: ProjectPermissions,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.tab_mut(tab_id)
            && tab.project_permissions != perms
        {
            tab.project_permissions = perms;
            cx.emit(AppEvent::TabPermissionsChanged { tab_id });
            cx.notify();
        }
    }

    pub fn set_active_ref_for_tab(&mut self, tab_id: TabId, git_ref: String) {
        if !git_ref.is_empty()
            && let Some(tab) = self.tab_mut(tab_id)
        {
            tab.active_ref = Some(git_ref);
        }
    }

    pub fn set_tab_busy(&mut self, tab_id: TabId, busy: bool, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab_mut(tab_id)
            && tab.busy != busy
        {
            tab.busy = busy;
            cx.notify();
        }
    }

    pub fn set_tab_status(&mut self, tab_id: TabId, status: impl Into<String>, cx: &mut Context<Self>) {
        if self.active_tab_id == tab_id {
            self.status = status.into();
            cx.notify();
        }
    }

    pub fn clear_tab_summary_on_evict(&mut self, tab_id: TabId) {
        if let Some(tab) = self.tab_mut(tab_id) {
            let web_url = tab.project.as_ref().map(|p| p.web_url.clone());
            tab.summary = ScreenContextSummary {
                active_web_url: web_url,
                ..ScreenContextSummary::default()
            };
        }
    }

    pub fn open_project_with_command(
        &mut self,
        project: Project,
        screen: Screen,
        cmd: ScreenCommand,
        cx: &mut Context<Self>,
    ) -> TabId {
        self.open_or_focus_project(project, screen, true, Some(cmd), cx)
    }

    pub fn open_or_focus_project(
        &mut self,
        project: Project,
        screen: Screen,
        force_screen: bool,
        opt_cmd: Option<ScreenCommand>,
        cx: &mut Context<Self>,
    ) -> TabId {
        if let Some(existing_id) = self.tabs.iter().find(|t| t.project_id() == Some(project.id)).map(|t| t.id) {
            let prev_active = self.active_tab_id;
            let drop_blank = prev_active != existing_id
                && self.tabs.len() > 1
                && self.tab(prev_active).is_some_and(TabRecord::is_blank_launcher);
            self.activate_tab(existing_id, cx);
            if drop_blank && let Some(blank_ix) = self.tab_index(prev_active) {
                self.tabs.remove(blank_ix);
                cx.emit(AppEvent::TabsChanged);
            }
            if self.tab(existing_id).is_some_and(|t| t.project.is_none()) {
                self.apply_hydrated_project(existing_id, project, cx);
            }
            let cur_screen = self.tab(existing_id).map(|t| t.screen).unwrap_or(screen);
            if force_screen || opt_cmd.is_some() || matches!(cur_screen, Screen::Projects | Screen::Groups) {
                self.set_screen(screen, cx);
            }
            if let Some(cmd) = opt_cmd {
                self.dispatch_command_to_tab(existing_id, cmd, cx);
            }
            return existing_id;
        }
        let default_ref = project.default_branch.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| "main".into());
        let init_target = if screen == Screen::ProjectOverview {
            NavTarget::OverviewDir { git_ref: default_ref, path: String::new() }
        } else {
            NavTarget::Screen
        };
        let init_entry = NavEntry { project_id: Some(project.id), screen, target: init_target };

        if self.active_tab().is_blank_launcher() {
            return self.bind_project_into_active_launcher(project, screen, init_entry, opt_cmd, cx);
        }

        let old_id = self.active_tab_id;
        self.restore_launcher_overlay_tab_if_needed(old_id, cx);
        let new_id = self.alloc_tab_id();
        let seq = self.next_access_seq();
        let project_path = project.path_with_namespace.clone();
        let mut new_tab = TabRecord::new_launcher(new_id, seq);
        new_tab.active_ref = project.default_branch.clone().filter(|s| !s.is_empty());
        new_tab.summary.active_web_url = Some(project.web_url.clone());
        new_tab.project = Some(project);
        new_tab.screen = screen;
        new_tab.history.reset(init_entry);
        let p_ep = new_tab.project_epoch;
        let insert_ix = self.tab_index(old_id).map(|i| i + 1).unwrap_or(self.tabs.len());
        self.tabs.insert(insert_ix, new_tab);
        self.active_tab_id = new_id;
        self.finish_project_tab_open(Some(old_id), new_id, p_ep, screen, project_path, opt_cmd, cx)
    }

    fn bind_project_into_active_launcher(
        &mut self,
        project: Project,
        screen: Screen,
        init_entry: NavEntry,
        opt_cmd: Option<ScreenCommand>,
        cx: &mut Context<Self>,
    ) -> TabId {
        let tab_id = self.active_tab_id;
        let seq = self.next_access_seq();
        let project_path = project.path_with_namespace.clone();
        let epoch = {
            let tab = self.active_tab_mut();
            tab.project_epoch = tab.project_epoch.wrapping_add(1);
            tab.pending_restore = None;
            tab.pending_screen_cmd = None;
            tab.active_group_path = None;
            tab.project_permissions = ProjectPermissions::unknown();
            tab.counts = TabCounts::default();
            tab.active_ref = project.default_branch.clone().filter(|s| !s.is_empty());
            tab.summary = ScreenContextSummary { active_web_url: Some(project.web_url.clone()), ..Default::default() };
            tab.project = Some(project);
            tab.screen = screen;
            tab.history.reset(init_entry);
            tab.last_accessed_seq = seq;
            tab.project_epoch
        };
        self.finish_project_tab_open(None, tab_id, epoch, screen, project_path, opt_cmd, cx)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_project_tab_open(
        &mut self,
        deactivated_id: Option<TabId>,
        tab_id: TabId,
        project_epoch: u64,
        screen: Screen,
        project_path: String,
        opt_cmd: Option<ScreenCommand>,
        cx: &mut Context<Self>,
    ) -> TabId {
        self.prefs.project = Some(project_path);
        self.reveal_nav();
        self.snapshot_active_host_tabs();
        self.save_prefs();
        if let Some(old_id) = deactivated_id {
            cx.emit(AppEvent::TabActiveChanged { tab_id: old_id, active: false });
            cx.emit(AppEvent::TabActiveChanged { tab_id, active: true });
        } else {
            cx.emit(AppEvent::TabProjectChanged { tab_id, epoch: project_epoch });
        }
        cx.emit(AppEvent::TabScreenChanged { tab_id, screen });
        cx.emit(AppEvent::TabsChanged);
        if let Some(cmd) = opt_cmd {
            self.dispatch_command_to_tab(tab_id, cmd, cx);
        }
        self.refresh_tab_counts(tab_id, cx);
        cx.notify();
        tab_id
    }

    fn restore_launcher_overlay_tab_if_needed(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        let restored = self.tab_mut(tab_id).and_then(|tab| {
            let pid = tab.project.as_ref()?.id;
            if !matches!(tab.screen, Screen::Projects | Screen::Groups) || !tab.history.can_go_back() {
                return None;
            }
            let prev = tab.history.go_back()?;
            if prev.project_id == Some(pid) && !matches!(prev.screen, Screen::Projects | Screen::Groups) {
                tab.screen = prev.screen;
                Some(prev.screen)
            } else {
                tab.history.go_forward();
                None
            }
        });
        if let Some(screen) = restored {
            cx.emit(AppEvent::TabScreenChanged { tab_id, screen });
        }
    }
}
