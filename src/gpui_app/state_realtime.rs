use gpui_kit::Context;

use crate::gitlab::realtime::{RealtimeConfig, RealtimeHub};
use crate::runtime::runtime_handle;

use super::state::AppState;
use super::state_types::AppEvent;

impl AppState {
    pub(super) fn stop_realtime_hub_silent(&mut self) {
        self.stop_user_realtime_silent();
        self.realtime = None;
    }

    pub(super) fn rebuild_realtime_hub_silent(&mut self) {
        if self.offline_mode || !self.is_authenticated() || !self.prefs.realtime_updates() {
            self.stop_user_realtime_silent();
            self.realtime = None;
            return;
        }
        let Some(client) = self.gitlab.clone() else {
            self.stop_user_realtime_silent();
            self.realtime = None;
            return;
        };
        if self
            .realtime
            .as_ref()
            .is_some_and(|hub| hub.host_epoch() == self.host_epoch)
        {
            return;
        }
        self.stop_user_realtime_silent();
        self.realtime = Some(RealtimeHub::new(client, self.host_epoch, runtime_handle()));
    }

    pub fn sync_realtime_hub(&mut self, cx: &mut Context<Self>) {
        let before = self.realtime.as_ref().map(RealtimeHub::host_epoch);
        self.rebuild_realtime_hub_silent();
        self.sync_user_realtime(cx);
        let after = self.realtime.as_ref().map(RealtimeHub::host_epoch);
        if before != after {
            cx.emit(AppEvent::RealtimeChanged);
        }
    }

    pub fn attach_realtime_hub_with_config(
        &mut self,
        config: RealtimeConfig,
        cx: &mut Context<Self>,
    ) {
        if self.offline_mode || !self.is_authenticated() || !self.prefs.realtime_updates() {
            self.stop_user_realtime_silent();
            self.realtime = None;
            cx.emit(AppEvent::RealtimeChanged);
            return;
        }
        let Some(client) = self.gitlab.clone() else {
            self.stop_user_realtime_silent();
            self.realtime = None;
            cx.emit(AppEvent::RealtimeChanged);
            return;
        };
        self.stop_user_realtime_silent();
        self.realtime = Some(RealtimeHub::with_config(
            client,
            self.host_epoch,
            runtime_handle(),
            config,
        ));
        self.sync_user_realtime(cx);
        cx.emit(AppEvent::RealtimeChanged);
    }

    pub fn set_offline_mode(&mut self, offline: bool, cx: &mut Context<Self>) {
        if self.offline_mode == offline {
            return;
        }
        self.offline_mode = offline;
        self.sync_realtime_hub(cx);
        cx.notify();
    }

    pub fn trigger_realtime_upgrade_probe(&self) {
        if let Some(hub) = &self.realtime {
            hub.trigger_upgrade_probe();
        }
    }
}
