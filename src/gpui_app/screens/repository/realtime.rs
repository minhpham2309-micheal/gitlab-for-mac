use std::time::{Duration, Instant};

use gpui_kit::{Context, Window};
use tokio::sync::broadcast::error::RecvError;

use crate::gitlab::realtime::{RealtimeEvent, RealtimeTopic};
use crate::nav::Screen;

use super::super::super::repo_cache::RepoCache;
use super::super::super::state::{AppEvent, ScreenCommand};
use super::RepositoryView;

const RT_DEBOUNCE_MS: u64 = 350;
const RECONNECT_RESYNC_COOLDOWN: Duration = Duration::from_secs(2);

fn is_pinned_commit_sha(git_ref: &str) -> bool {
    git_ref.len() == 40 && git_ref.bytes().all(|b| b.is_ascii_hexdigit())
}

impl RepositoryView {
    pub fn active_realtime_lease_count(&self) -> usize {
        self.rt_leases.len()
    }

    pub(super) fn stop_repo_realtime(&mut self) {
        self.rt_leases.clear();
        (self.rt_task, self.rt_debounce_task) = (None, None);
    }

    pub(super) fn sync_repo_realtime(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let (active, project_id, has_hub) = {
            let st = self.state.read(cx);
            (
                st.is_tab_screen_active(tab_id, Screen::Repository),
                st.tab(tab_id).and_then(|t| t.project_id()),
                st.realtime.is_some(),
            )
        };
        if !active || !has_hub || project_id.is_none() {
            self.stop_repo_realtime();
            return;
        }
        let project_id = project_id.unwrap();
        self.ensure_repo_rt_listener(cx);
        let topic = RealtimeTopic::CiPipelineStatuses { project_id };
        if !self.rt_leases.contains_key(&topic)
            && let Some(hub) = self.state.read(cx).realtime.as_ref()
        {
            self.rt_leases.insert(topic.clone(), hub.subscribe(topic.clone()));
        }
        self.rt_leases.retain(|t, _| t == &topic);
    }

    fn ensure_repo_rt_listener(&mut self, cx: &mut Context<Self>) {
        if self.rt_task.is_some() { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let (Some(hub), Some(tab)) = (st.realtime.as_ref(), st.tab(tab_id)) else { return; };
        let Some(project_id) = tab.project_id() else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let mut rx = hub.events();
        self.rt_task = Some(cx.spawn(async move |this, cx| loop {
            match rx.recv().await {
                Ok(ev) => if !matches!(this.update(cx, |v, cx| v.handle_repo_rt_event(ev, h_ep, p_ep, project_id, cx)), Ok(true)) { break; },
                Err(RecvError::Lagged(_)) => if !matches!(this.update(cx, |v, cx| v.handle_repo_rt_lagged(h_ep, p_ep, cx)), Ok(true)) { break; },
                Err(RecvError::Closed) => {
                    let _ = this.update(cx, |v, _| v.rt_task = None);
                    break;
                }
            }
        }));
    }

    fn is_repo_rt_ctx_valid(&self, h_ep: u64, p_ep: u64, cx: &Context<Self>) -> bool {
        let cur = self.state.read(cx);
        cur.host_epoch == h_ep
            && cur.is_tab_screen_active(self.tab_id, Screen::Repository)
            && cur.tab(self.tab_id).is_some_and(|t| t.project_epoch == p_ep)
    }

    fn handle_repo_rt_lagged(&mut self, h_ep: u64, p_ep: u64, cx: &mut Context<Self>) -> bool {
        if !self.is_repo_rt_ctx_valid(h_ep, p_ep, cx) { self.rt_task = None; return false; }
        self.schedule_repo_rt_refresh(cx);
        self.sync_repo_realtime(cx);
        true
    }

    fn handle_repo_rt_event(
        &mut self, ev: RealtimeEvent, h_ep: u64, p_ep: u64, project_id: u64, cx: &mut Context<Self>,
    ) -> bool {
        if ev.host_epoch() != h_ep || !self.is_repo_rt_ctx_valid(h_ep, p_ep, cx) {
            self.rt_task = None;
            return false;
        }
        match ev {
            RealtimeEvent::PipelineUpdated { project_id: ev_pid, pipeline_id, .. } => {
                if ev_pid.is_some_and(|pid| pid != project_id) || is_pinned_commit_sha(&self.active_ref) {
                    return true;
                }
                if self.rt_last_pipeline_id == Some(pipeline_id) {
                    return true;
                }
                self.rt_last_pipeline_id = Some(pipeline_id);
                if let Some(origin) = self.state.read(cx).gitlab.as_ref().map(|c| c.origin().ascii_serialization())
                    && let Some(cache) = cx.try_global::<RepoCache>().cloned()
                {
                    cache.invalidate_project(&origin, project_id);
                }
                self.schedule_repo_rt_refresh(cx);
            }
            RealtimeEvent::Reconnected { .. } => {
                let now = Instant::now();
                let ready = self.rt_last_resync.is_none_or(|t| now.saturating_duration_since(t) >= RECONNECT_RESYNC_COOLDOWN);
                self.sync_repo_realtime(cx);
                if ready && !is_pinned_commit_sha(&self.active_ref) {
                    self.rt_last_resync = Some(now);
                    self.schedule_repo_rt_refresh(cx);
                }
            }
            RealtimeEvent::TopicStateChanged { .. } | RealtimeEvent::TransportStateChanged { .. } | RealtimeEvent::CapabilityChanged { .. } => {
                self.sync_repo_realtime(cx);
            }
            _ => {}
        }
        true
    }

    fn schedule_repo_rt_refresh(&mut self, cx: &mut Context<Self>) {
        if self.rt_debounce_task.is_some() { return; }
        self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(RT_DEBOUNCE_MS)).await;
            let _ = this.update(cx, |v, cx| {
                v.rt_debounce_task = None;
                if v.state.read(cx).is_tab_screen_active(v.tab_id, Screen::Repository) {
                    let to_reload: Vec<String> = std::iter::once(String::new()).chain(v.expanded_dirs.iter().cloned()).collect();
                    for dir in to_reload { v.load_dir(dir, true, cx); }
                }
            });
        }));
    }

    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => self.reset_for_project(window, cx),
            AppEvent::RealtimeChanged => self.sync_repo_realtime(cx),
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } if scope.repo => {
                let st = self.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(self.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    self.dirty_repo = true;
                    if st.is_tab_screen_active(self.tab_id, Screen::Repository) {
                        self.revalidate_on_activate(window, cx);
                    }
                }
            }
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.reset_for_project(window, cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Repository) {
                    self.load_dir(String::new(), false, cx);
                    self.sync_repo_realtime(cx);
                }
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == self.tab_id => {
                if *screen == Screen::Repository && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Repository) {
                    self.revalidate_on_activate(window, cx);
                } else {
                    self.sync_repo_realtime(cx);
                }
            }
            AppEvent::TabActiveChanged { tab_id, active } if *tab_id == self.tab_id => {
                if *active && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Repository) {
                    self.revalidate_on_activate(window, cx);
                } else {
                    self.sync_repo_realtime(cx);
                }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::OpenRepoFile { .. } } if *tab_id == self.tab_id => {
                if let Some(ScreenCommand::OpenRepoFile { project_id, git_ref, path, blob_sha, line }) =
                    self.state.update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Repository))
                    && self.state.read(cx).tab(self.tab_id).and_then(|t| t.project_id()) == Some(project_id)
                {
                    self.open_file_request(path, git_ref, blob_sha, line, window, cx);
                }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::FocusLogSearch }
                if *tab_id == self.tab_id && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Repository) =>
            {
                self.open_in_file_search(cx);
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::Refresh }
                if *tab_id == self.tab_id && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Repository) =>
            {
                let to_reload: Vec<String> = std::iter::once(String::new()).chain(self.expanded_dirs.iter().cloned()).collect();
                self.dirs.clear();
                self.dir_tasks.clear();
                for dir in to_reload { self.load_dir(dir, true, cx); }
            }
            _ => {}
        }
    }
}
