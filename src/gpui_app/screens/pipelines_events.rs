use gpui_kit::{Context, Focusable as _, Window};

use crate::gitlab::job_is_live;
use crate::nav::Screen;

use super::super::state::{AppEvent, ScreenCommand};
use super::pipelines::PipelinesView;

impl PipelinesView {
    pub fn has_active_pollers(&self) -> bool {
        self.ci_poll_task.is_some() || self.trace_poll_task.is_some()
    }

    pub fn log_line_count(&self) -> usize {
        self.log_model.line_count()
    }

    pub fn set_fixture_log_chunk(&mut self, text: &str, cx: &mut Context<Self>) {
        self.push_log_bytes(text.as_bytes(), cx);
    }

    pub(super) fn bootstrap_on_mount(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Pipelines);
        self.visible = active;
        if !active {
            return;
        }
        if let Some(cmd) = self
            .state
            .update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Pipelines))
        {
            self.handle_command(cmd, window, cx);
            self.sync_realtime_leases(cx);
            self.sync_summary(cx);
            return;
        }
        if self.pipelines.is_empty() && self.load_task.is_none() {
            self.load_pipelines(cx);
        }
        self.sync_realtime_leases(cx);
        self.sync_summary(cx);
    }

    pub(super) fn handle_app_event(
        &mut self,
        ev: &AppEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            AppEvent::HostChanged { .. } => {
                self.visible = false;
                self.reset_all(cx);
            }
            AppEvent::RealtimeChanged => {
                self.rt_leases.clear();
                self.rt_task = None;
                self.rt_debounce_task = None;
                self.rt_refresh_in_flight = false;
                self.rt_refresh_dirty = false;
                if self.visible {
                    self.sync_realtime_leases(cx);
                }
            }
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } if scope.pipelines || scope.repo => {
                let st = self.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(self.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    self.list_dirty = true;
                    if self.visible {
                        self.list_dirty = false;
                        self.load_pipelines(cx);
                    }
                }
            }
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.reset_all(cx);
                self.visible = self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Pipelines);
                if self.visible {
                    self.load_pipelines(cx);
                    self.sync_realtime_leases(cx);
                }
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == self.tab_id => {
                let now_visible = *screen == Screen::Pipelines
                    && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Pipelines);
                self.apply_visibility(now_visible, cx);
                if *screen != Screen::Pipelines {
                    self.clear_screen_summary(cx);
                }
            }
            AppEvent::TabActiveChanged { tab_id, active } if *tab_id == self.tab_id => {
                let now_visible = *active
                    && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Pipelines);
                self.apply_visibility(now_visible, cx);
            }
            AppEvent::PrefsChanged => {
                let prefs = &self.state.read(cx).prefs;
                self.wrap_lines = prefs.default_log_wrap;
                self.graph_zoom_pct = prefs.pipeline_graph_zoom();
                cx.notify();
            }
            AppEvent::TabPermissionsChanged { tab_id } if *tab_id == self.tab_id => cx.notify(),
            AppEvent::TabCommand { tab_id, cmd } if *tab_id == self.tab_id => match cmd {
                ScreenCommand::OpenPipeline { .. } | ScreenCommand::RunPipeline => {
                    if let Some(queued) = self
                        .state
                        .update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Pipelines))
                    {
                        self.handle_command(queued, window, cx);
                    }
                }
                _ => {
                    if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Pipelines) {
                        self.handle_command(cmd.clone(), window, cx);
                    }
                }
            },
            _ => {}
        }
    }

    fn apply_visibility(&mut self, now_visible: bool, cx: &mut Context<Self>) {
        self.visible = now_visible;
        if now_visible {
            let stale = self.last_loaded_at.is_none_or(|t| t.elapsed() >= super::super::state::SWR_REVALIDATE_AGE);
            if (self.pipelines.is_empty() || self.list_dirty || stale) && self.load_task.is_none() {
                self.list_dirty = false;
                self.load_pipelines(cx);
            }
            self.sync_realtime_leases(cx);
            if self.selected_job.as_ref().is_some_and(|j| job_is_live(&j.status)) {
                self.start_trace_stream(true, cx);
            }
            self.sync_summary(cx);
        } else {
            // Pause active polling & drop WS leases without wiping loaded pipelines or log buffer.
            self.stop_realtime();
            self.trace_poll_task = None;
        }
    }

    fn clear_screen_summary(&self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        self.state.update(cx, |s, _| {
            let Some(tab) = s.tab_mut(tab_id) else { return; };
            tab.summary.has_active_job = false;
            tab.summary.active_job_id = None;
            tab.summary.active_job_manual = false;
            tab.summary.active_pipeline_id = None;
            tab.summary.active_pipeline_live = false;
            tab.summary.following_log = false;
            tab.summary.active_job_label = None;
            tab.summary.active_pipeline_label = None;
            tab.summary.active_web_url = tab.project.as_ref().map(|p| p.web_url.clone());
        });
    }

    pub(super) fn handle_command(
        &mut self,
        cmd: ScreenCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let st = self.state.read(cx);
        let can_ci = st.tab(self.tab_id).is_some_and(|t| t.project_permissions.can_run_pipelines());
        let active = self.visible && st.is_tab_screen_active(self.tab_id, Screen::Pipelines);
        match cmd {
            ScreenCommand::Refresh if active => self.load_pipelines(cx),
            ScreenCommand::ToggleFollowLog if active => self.toggle_auto_scroll(cx),
            ScreenCommand::FocusLogSearch if active => self.search_input.focus_handle(cx).focus(window, cx),
            ScreenCommand::ClearLogSearch if active => self.clear_log_search(window, cx),
            ScreenCommand::LogFindNext if active => self.jump_search(true, cx),
            ScreenCommand::LogFindPrev if active => self.jump_search(false, cx),
            ScreenCommand::CopyFullLog if active => self.copy_all_log(cx),
            ScreenCommand::RunPipeline if can_ci && active => self.open_run_pipeline_dialog(window, cx),
            ScreenCommand::RetryPipeline if can_ci && active => self.run_pipeline_action("retry", cx),
            ScreenCommand::CancelPipeline if can_ci && active => self.run_pipeline_action("cancel", cx),
            ScreenCommand::RetryJob if can_ci && active => {
                if let Some(j) = self.selected_job.as_ref() { self.run_job_action(j.id, "retry", cx); }
            }
            ScreenCommand::CancelJob if can_ci && active => {
                if let Some(j) = self.selected_job.as_ref().filter(|j| job_is_live(&j.status)) {
                    self.run_job_action(j.id, "cancel", cx);
                }
            }
            ScreenCommand::PlayJob if can_ci && active => {
                if let Some(j) = self.selected_job.as_ref().filter(|j| j.status == "manual") {
                    self.run_job_action(j.id, "play", cx);
                }
            }
            ScreenCommand::DownloadArtifacts if active => {
                if let Some(j) = self.selected_job.as_ref() { self.download_artifacts(j.id, window, cx); }
            }
            ScreenCommand::OpenPipeline { pipeline_id } => {
                if let Some(found) = self.pipelines.iter().find(|p| p.id == pipeline_id).cloned() {
                    self.pending_pipeline_id = None;
                    self.select_pipeline(found, cx);
                } else {
                    self.pending_pipeline_id = Some(pipeline_id);
                    self.load_pipelines(cx);
                }
            }
            _ => {}
        }
    }

    pub(super) fn reset_all(&mut self, cx: &mut Context<Self>) {
        self.stop_realtime();
        (self.load_task, self.jobs_task, self.trace_poll_task) = (None, None, None);
        (self.list_dirty, self.last_loaded_at) = (false, None);
        (self.action_task, self.download_task, self.branches_task) = (None, None, None);
        self.pipelines.clear();
        (self.selected_pipeline, self.selected_detail, self.selected_test_summary, self.pending_pipeline_id) = (None, None, None, None);
        self.selected_stage_ids.clear();
        self.stages_cache.clear();
        self.jobs.clear();
        self.bridges.clear();
        self.selected_job = None;
        self.branches.clear();
        self.wipe_log();
        self.sync_summary(cx);
        cx.notify();
    }
}
