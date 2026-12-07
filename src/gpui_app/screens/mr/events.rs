use gpui_kit::{component::diff::DiffMode, App, Context};

use crate::nav::Screen;

use super::super::super::state::{AppEvent, ScreenCommand};
use super::MergeRequestsView;

impl MergeRequestsView {
    pub fn has_active_pollers(&self) -> bool {
        self.pipelines_hydrate_task.is_some() || self.recheck_task.is_some()
    }

    pub fn mr_count(&self) -> usize {
        self.mrs.len()
    }

    pub fn set_fixture_comment_draft(&mut self, text: &str, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        self.comment_input.update(cx, |inp, cx| inp.set_value(text.to_string(), window, cx));
        cx.notify();
    }

    pub fn set_fixture_reply_and_inline_drafts(
        &mut self,
        reply: &str,
        inline: &str,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        self.reply_input.update(cx, |inp, cx| inp.set_value(reply.to_string(), window, cx));
        self.inline_input.update(cx, |inp, cx| inp.set_value(inline.to_string(), window, cx));
        cx.notify();
    }

    pub fn has_unsent_draft(&self, cx: &App) -> bool {
        !self.comment_input.read(cx).value().trim().is_empty()
            || !self.reply_input.read(cx).value().trim().is_empty()
            || !self.inline_input.read(cx).value().trim().is_empty()
            || (self.edit_commit_msg && !self.commit_msg_input.read(cx).value().trim().is_empty())
    }

    pub(super) fn bootstrap_on_mount(&mut self, cx: &mut Context<Self>) {
        if !self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::MergeRequests) {
            return;
        }
        if let Some(cmd) = self
            .state
            .update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::MergeRequests))
        {
            self.apply_queued_command(cmd, cx);
            self.sync_mr_realtime(cx);
            self.sync_summary(cx);
            return;
        }
        if self.mrs.is_empty() && !self.list_loading && self.selected.is_none() && self.pending_iid.is_none() {
            self.load_list(cx);
        }
        self.sync_mr_realtime(cx);
        self.sync_summary(cx);
    }

    fn apply_queued_command(&mut self, cmd: ScreenCommand, cx: &mut Context<Self>) {
        match cmd {
            ScreenCommand::ShowMrList => {
                self.show_list_without_history(cx);
                if self.mrs.is_empty() && !self.list_loading && self.selected.is_none() {
                    self.load_list(cx);
                }
            }
            ScreenCommand::OpenMr { project_id, iid } => {
                let tab_pid = self.state.read(cx).tab(self.tab_id).and_then(|t| t.project_id());
                if project_id == 0 || tab_pid == Some(project_id) {
                    self.open_mr_by_iid(iid, cx);
                }
            }
            _ => {}
        }
    }

    fn clear_screen_summary(&self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        self.state.update(cx, |s, _| {
            let Some(tab) = s.tab_mut(tab_id) else { return; };
            tab.summary.can_review_mr = false;
            tab.summary.can_approve_mr = false;
            tab.summary.can_merge_mr = false;
            tab.summary.can_close_mr = false;
            tab.summary.active_mr_iid = None;
            tab.summary.active_mr_label = None;
            tab.summary.active_web_url = tab.project.as_ref().map(|p| p.web_url.clone());
        });
    }

    fn pause_pollers(&mut self) {
        self.stop_mr_realtime();
        self.pipelines_hydrate_task = None;
        self.recheck_task = None;
    }

    fn resume_when_active(&mut self, cx: &mut Context<Self>) {
        if !self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::MergeRequests) {
            return;
        }
        if !self.list_loading && self.selected.is_none() && self.pending_iid.is_none() {
            let stale = self.list_last_loaded_at.is_none_or(|t| t.elapsed() >= super::super::super::state::SWR_REVALIDATE_AGE);
            if self.mrs.is_empty() || self.list_dirty || stale {
                self.list_dirty = false;
                self.load_list(cx);
            }
        }
        self.sync_mr_realtime(cx);
        self.sync_summary(cx);
    }

    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => self.reset_state(cx),
            AppEvent::RealtimeChanged => {
                self.stop_mr_realtime();
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::MergeRequests) {
                    self.sync_mr_realtime(cx);
                }
            }
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } => {
                let st = self.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(self.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    if scope.mrs || scope.pipelines {
                        self.list_dirty = true;
                        if st.is_tab_screen_active(self.tab_id, Screen::MergeRequests) && self.selected.is_none() && !self.list_loading {
                            self.list_dirty = false;
                            self.load_list(cx);
                        }
                    }
                    if scope.todos && self.todo_added {
                        self.todo_added = false;
                        cx.notify();
                    }
                    if scope.manage_members {
                        self.members_loaded = false;
                    }
                }
            }
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.reset_state(cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::MergeRequests) {
                    self.load_list(cx);
                    self.sync_mr_realtime(cx);
                }
            }
            AppEvent::TabPermissionsChanged { tab_id } if *tab_id == self.tab_id => {
                self.sync_summary(cx);
                self.overview_list.remeasure();
                cx.notify();
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == self.tab_id => {
                if *screen == Screen::MergeRequests {
                    self.resume_when_active(cx);
                } else {
                    self.pause_pollers();
                    self.clear_screen_summary(cx);
                }
            }
            AppEvent::TabActiveChanged { tab_id, active } if *tab_id == self.tab_id => {
                if *active {
                    self.resume_when_active(cx);
                } else {
                    self.pause_pollers();
                }
            }
            AppEvent::TabCommand { tab_id, cmd } if *tab_id == self.tab_id => match cmd {
                ScreenCommand::ShowMrList | ScreenCommand::OpenMr { .. } => {
                    if let Some(queued) = self
                        .state
                        .update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::MergeRequests))
                    {
                        self.apply_queued_command(queued, cx);
                    }
                }
                ScreenCommand::Refresh
                    if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::MergeRequests) =>
                {
                    if let Some(mr) = self.selected.clone() {
                        self.select_mr(mr, false, cx);
                    } else {
                        self.load_list(cx);
                    }
                }
                ScreenCommand::ApproveMr
                    if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::MergeRequests) =>
                {
                    self.exec_mr_mutation("approve", cx);
                }
                ScreenCommand::MergeMr
                    if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::MergeRequests) =>
                {
                    self.exec_mr_mutation("merge", cx);
                }
                ScreenCommand::CloseMr
                    if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::MergeRequests) =>
                {
                    self.exec_mr_mutation("close", cx);
                }
                _ => {}
            },
            AppEvent::PrefsChanged => {
                let m = if self.state.read(cx).prefs.default_diff_split { DiffMode::Split } else { DiffMode::Unified };
                self.diff_state.update(cx, |ds, cx| ds.set_mode(m, cx));
            }
            _ => {}
        }
    }
}
