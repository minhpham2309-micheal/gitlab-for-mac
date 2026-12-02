use std::time::{Duration, Instant};

use gpui_kit::Context;
use tokio::sync::broadcast::error::RecvError;

use crate::gitlab::realtime::{RealtimeEvent, RealtimeTopic};
use crate::nav::Screen;

use super::super::super::state::{AppEvent, ScreenCommand};
use super::schedules::SchedulesView;

const RT_DEBOUNCE_MS: u64 = 350;
const RECONNECT_RESYNC_COOLDOWN: Duration = Duration::from_secs(2);

impl SchedulesView {
    pub fn active_realtime_lease_count(&self) -> usize {
        self.rt_leases.len()
    }

    pub fn schedules_count(&self) -> usize {
        self.schedules.len()
    }

    pub(super) fn stop_schedules_realtime(&mut self) {
        self.rt_leases.clear();
        (self.rt_task, self.rt_debounce_task) = (None, None);
    }

    pub(super) fn sync_schedules_realtime(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let (active, project_id, has_hub) = {
            let st = self.state.read(cx);
            (
                st.is_tab_screen_active(tab_id, Screen::Schedules),
                st.tab(tab_id).and_then(|t| t.project_id()),
                st.realtime.is_some(),
            )
        };
        if !active || !has_hub || project_id.is_none() {
            self.stop_schedules_realtime();
            return;
        }
        let project_id = project_id.unwrap();
        self.ensure_schedules_rt_listener(cx);
        let topic = RealtimeTopic::CiPipelineScheduleStatus { project_id };
        if !self.rt_leases.contains_key(&topic)
            && let Some(hub) = self.state.read(cx).realtime.as_ref()
        {
            self.rt_leases.insert(topic.clone(), hub.subscribe(topic.clone()));
        }
        self.rt_leases.retain(|t, _| t == &topic);
    }

    fn ensure_schedules_rt_listener(&mut self, cx: &mut Context<Self>) {
        if self.rt_task.is_some() { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let (Some(hub), Some(tab)) = (st.realtime.as_ref(), st.tab(tab_id)) else { return; };
        let Some(project_id) = tab.project_id() else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let mut rx = hub.events();
        self.rt_task = Some(cx.spawn(async move |this, cx| loop {
            match rx.recv().await {
                Ok(ev) => if !matches!(this.update(cx, |v, cx| v.handle_schedules_rt_event(ev, h_ep, p_ep, project_id, cx)), Ok(true)) { break; },
                Err(RecvError::Lagged(_)) => if !matches!(this.update(cx, |v, cx| v.handle_schedules_rt_lagged(h_ep, p_ep, cx)), Ok(true)) { break; },
                Err(RecvError::Closed) => { let _ = this.update(cx, |v, _| v.rt_task = None); break; }
            }
        }));
    }

    fn is_schedules_rt_ctx_valid(&self, h_ep: u64, p_ep: u64, cx: &Context<Self>) -> bool {
        let cur = self.state.read(cx);
        cur.host_epoch == h_ep
            && cur.is_tab_screen_active(self.tab_id, Screen::Schedules)
            && cur.tab(self.tab_id).is_some_and(|t| t.project_epoch == p_ep)
    }

    fn handle_schedules_rt_lagged(&mut self, h_ep: u64, p_ep: u64, cx: &mut Context<Self>) -> bool {
        if !self.is_schedules_rt_ctx_valid(h_ep, p_ep, cx) { self.rt_task = None; return false; }
        self.schedule_schedules_rt_refresh(cx);
        self.sync_schedules_realtime(cx);
        true
    }

    fn handle_schedules_rt_event(
        &mut self, ev: RealtimeEvent, h_ep: u64, p_ep: u64, project_id: u64, cx: &mut Context<Self>,
    ) -> bool {
        if ev.host_epoch() != h_ep || !self.is_schedules_rt_ctx_valid(h_ep, p_ep, cx) {
            self.rt_task = None;
            return false;
        }
        match ev {
            RealtimeEvent::PipelineScheduleUpdated { project_id: ev_pid, .. } if ev_pid == project_id => {
                self.schedule_schedules_rt_refresh(cx);
            }
            RealtimeEvent::Reconnected { .. } => {
                let now = Instant::now();
                let ready = self.rt_last_resync.is_none_or(|t| now.saturating_duration_since(t) >= RECONNECT_RESYNC_COOLDOWN);
                self.sync_schedules_realtime(cx);
                if ready {
                    self.rt_last_resync = Some(now);
                    self.schedule_schedules_rt_refresh(cx);
                }
            }
            RealtimeEvent::TopicStateChanged { .. } | RealtimeEvent::TransportStateChanged { .. } | RealtimeEvent::CapabilityChanged { .. } => {
                self.sync_schedules_realtime(cx);
            }
            _ => {}
        }
        true
    }

    fn schedule_schedules_rt_refresh(&mut self, cx: &mut Context<Self>) {
        if self.rt_debounce_task.is_some() { return; }
        self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(RT_DEBOUNCE_MS)).await;
            let _ = this.update(cx, |v, cx| {
                v.rt_debounce_task = None;
                if v.state.read(cx).is_tab_screen_active(v.tab_id, Screen::Schedules) {
                    v.load_inner(true, cx);
                }
            });
        }));
    }

    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => self.reset(cx),
            AppEvent::RealtimeChanged => self.sync_schedules_realtime(cx),
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } if scope.schedules => {
                let st = self.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(self.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    self.dirty = true;
                    if st.is_tab_screen_active(self.tab_id, Screen::Schedules) { self.revalidate(cx); }
                }
            }
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.reset(cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Schedules) {
                    self.sync_schedules_realtime(cx);
                    self.load_inner(false, cx);
                }
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == self.tab_id => {
                if *screen == Screen::Schedules && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Schedules) {
                    self.revalidate(cx);
                } else {
                    self.stop_schedules_realtime();
                }
            }
            AppEvent::TabActiveChanged { tab_id, active } if *tab_id == self.tab_id => {
                if *active && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Schedules) {
                    self.revalidate(cx);
                } else {
                    self.stop_schedules_realtime();
                }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::Refresh }
                if *tab_id == self.tab_id && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Schedules) =>
            {
                self.load_inner(false, cx);
            }
            AppEvent::TabPermissionsChanged { tab_id } if *tab_id == self.tab_id => cx.notify(),
            _ => {}
        }
    }
}
