use std::time::Duration;

use gpui_kit::Context;
use tokio::sync::broadcast::error::RecvError;

use crate::gitlab::realtime::{RealtimeEvent, RealtimeTopic};

use super::state::AppState;
use super::state_invalidation::ProjectInvalidation;

const USER_RT_DEBOUNCE_MS: u64 = 350;

impl AppState {
    pub fn has_user_realtime_lease(&self) -> bool {
        self.user_rt_lease.is_some()
    }

    pub(super) fn stop_user_realtime_silent(&mut self) {
        self.user_rt_lease = None;
        self.user_rt_user_id = None;
        self.user_rt_task = None;
        self.user_rt_debounce = None;
    }

    pub fn sync_user_realtime(&mut self, cx: &mut Context<Self>) {
        if self.offline_mode || !self.is_authenticated() || !self.prefs.realtime_updates() {
            self.stop_user_realtime_silent();
            return;
        }
        let (Some(hub_epoch), Some(user_id)) = (
            self.realtime.as_ref().map(|h| h.host_epoch()),
            self.current_user.as_ref().map(|u| u.id),
        ) else {
            self.stop_user_realtime_silent();
            return;
        };
        let h_ep = self.host_epoch;
        if self.user_rt_lease.is_some()
            && self.user_rt_user_id == Some(user_id)
            && self.user_rt_task.is_some()
            && hub_epoch == h_ep
        {
            return;
        }
        self.stop_user_realtime_silent();
        let Some(hub) = self.realtime.as_ref() else { return; };
        let mut rx = hub.events();
        let lease = hub.subscribe(RealtimeTopic::UserMergeRequest { user_id });
        self.user_rt_lease = Some(lease);
        self.user_rt_user_id = Some(user_id);
        self.user_rt_task = Some(cx.spawn(async move |this, cx| loop {
            match rx.recv().await {
                Ok(ev) => {
                    let keep = matches!(
                        this.update(cx, |s, cx| s.handle_user_rt_event(ev, h_ep, user_id, cx)),
                        Ok(true)
                    );
                    if !keep {
                        break;
                    }
                }
                Err(RecvError::Lagged(_)) => {
                    let keep = matches!(
                        this.update(cx, |s, cx| {
                            if s.host_epoch != h_ep {
                                s.user_rt_task = None;
                                return false;
                            }
                            s.schedule_user_mr_refresh(cx);
                            true
                        }),
                        Ok(true)
                    );
                    if !keep {
                        break;
                    }
                }
                Err(RecvError::Closed) => {
                    let _ = this.update(cx, |s, _| s.user_rt_task = None);
                    break;
                }
            }
        }));
    }

    fn handle_user_rt_event(
        &mut self,
        ev: RealtimeEvent,
        h_ep: u64,
        user_id: u64,
        cx: &mut Context<Self>,
    ) -> bool {
        if ev.host_epoch() != h_ep
            || self.host_epoch != h_ep
            || self.realtime.is_none()
            || self.current_user.as_ref().map(|u| u.id) != Some(user_id)
        {
            self.user_rt_task = None;
            return false;
        }
        if matches!(ev, RealtimeEvent::UserMergeRequestUpdated { user_id: uid, .. } if uid == user_id)
        {
            self.schedule_user_mr_refresh(cx);
        }
        true
    }

    fn schedule_user_mr_refresh(&mut self, cx: &mut Context<Self>) {
        if self.user_rt_debounce.is_some() {
            return;
        }
        let h_ep = self.host_epoch;
        self.user_rt_debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(USER_RT_DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |s, cx| {
                s.user_rt_debounce = None;
                if s.host_epoch != h_ep || s.offline_mode || !s.is_authenticated() {
                    return;
                }
                let active_tid = s.active_tab_id;
                s.refresh_tab_counts(active_tid, cx);
                s.refresh_todos_count(cx);
                if let Some(pid) = s.active_tab().project_id() {
                    s.notify_project_changed(pid, ProjectInvalidation::AFTER_MR_MUTATION, cx);
                }
            });
        }));
    }
}
