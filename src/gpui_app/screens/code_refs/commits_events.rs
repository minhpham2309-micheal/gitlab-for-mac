use gpui_kit::{component::diff::DiffMode, Context, Window};

use crate::nav::Screen;

use super::super::super::state::{AppEvent, ScreenCommand};
use super::commits::CommitsView;

impl CommitsView {
    pub(super) fn bootstrap_on_mount(&mut self, cx: &mut Context<Self>) {
        if !self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Commits) { return; }
        if let Some(ScreenCommand::OpenCommitHistory { git_ref, path }) =
            self.state.update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Commits))
        {
            self.apply_open_commit_history(git_ref, path, cx);
            return;
        }
        if self.commits.is_empty() && !self.loading { self.load_page(1, false, cx); }
    }

    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => {
                self.ref_switcher.reset(window, cx);
                self.reset(cx);
            }
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.ref_switcher.reset(window, cx);
                self.reset(cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Commits) {
                    self.load_page(1, false, cx);
                }
            }
            AppEvent::TabScreenChanged { tab_id, screen }
                if *tab_id == self.tab_id && *screen == Screen::Commits =>
            {
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Commits)
                    && self.commits.is_empty() && !self.loading
                {
                    self.load_page(1, false, cx);
                }
            }
            AppEvent::TabActiveChanged { tab_id, active: true } if *tab_id == self.tab_id => {
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Commits)
                    && self.commits.is_empty() && !self.loading
                {
                    self.load_page(1, false, cx);
                }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::OpenCommitHistory { .. } }
                if *tab_id == self.tab_id =>
            {
                if let Some(ScreenCommand::OpenCommitHistory { git_ref, path }) =
                    self.state.update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Commits))
                {
                    self.apply_open_commit_history(git_ref, path, cx);
                }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::Refresh }
                if *tab_id == self.tab_id && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Commits) =>
            {
                self.load_page(1, false, cx);
            }
            AppEvent::PrefsChanged => {
                let m = if self.state.read(cx).prefs.default_diff_split { DiffMode::Split } else { DiffMode::Unified };
                self.diff_state.update(cx, |ds, cx| ds.set_mode(m, cx));
            }
            _ => {}
        }
    }

    fn apply_open_commit_history(&mut self, git_ref: Option<String>, path: Option<String>, cx: &mut Context<Self>) {
        if let Some(r) = git_ref.filter(|s| !s.is_empty()) { self.git_ref = r; }
        self.path_filter = path.filter(|s| !s.is_empty());
        (self.selected_sha, self.split_mode) = (None, false);
        self.clear_diff(cx);
        self.load_page(1, false, cx);
    }

    pub(super) fn reset(&mut self, cx: &mut Context<Self>) {
        (self.list_task, self.path_filter, self.selected_sha, self.split_mode, self.page, self.loading) =
            (None, None, None, false, 1, false);
        self.git_ref = self.state.read(cx).tab(self.tab_id).map(|t| t.current_ref_or_default()).unwrap_or_else(|| "main".into());
        self.commits.clear();
        self.branches.clear();
        self.tags.clear();
        self.sha_pipelines.clear();
        self.sha_tags.clear();
        self.clear_diff(cx);
        cx.notify();
    }
}
