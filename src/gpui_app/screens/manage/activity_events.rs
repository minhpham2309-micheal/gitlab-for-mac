use std::time::Instant;

use gpui_kit::Context;

use crate::gitlab::ActivityFilterTab;
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::state::{AppEvent, ScreenCommand, SWR_REVALIDATE_AGE};
use super::activity::{ActivityView, ACTIVITY_PER_PAGE};
use super::activity_model::activity_web_url;

impl ActivityView {
    pub(super) fn sync_web_url(&self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        self.state.update(cx, |s, _| {
            if let Some(tab) = s.tab_mut(tab_id) {
                tab.summary.active_web_url = tab.project.as_ref().and_then(|p| activity_web_url(&p.web_url));
            }
        });
    }

    pub(super) fn reset(&mut self, cx: &mut Context<Self>) {
        self.req_seq = self.req_seq.wrapping_add(1);
        (self.load_task, self.page, self.next_page, self.loading, self.error) = (None, 1, None, false, None);
        (self.last_loaded_at, self.dirty) = (None, false);
        self.events.clear();
        cx.notify();
    }

    pub(super) fn maybe_revalidate(&mut self, cx: &mut Context<Self>) {
        self.sync_web_url(cx);
        if self.loading { return; }
        let stale = self.last_loaded_at.is_none_or(|t| t.elapsed() >= SWR_REVALIDATE_AGE);
        if self.events.is_empty() || self.dirty || stale {
            self.dirty = false;
            self.load_page(self.page, cx);
        }
    }

    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => self.reset(cx),
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.reset(cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Activity) {
                    self.sync_web_url(cx);
                    self.load_page(1, cx);
                }
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == self.tab_id => {
                if *screen == Screen::Activity { self.maybe_revalidate(cx); }
            }
            AppEvent::TabActiveChanged { tab_id, active: true } if *tab_id == self.tab_id => {
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Activity) {
                    self.maybe_revalidate(cx);
                }
            }
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } if scope.manage_activity => {
                let st = self.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(self.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    self.dirty = true;
                    if st.is_tab_screen_active(self.tab_id, Screen::Activity) && !self.loading {
                        self.dirty = false;
                        self.load_page(self.page, cx);
                    }
                }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::Refresh }
                if *tab_id == self.tab_id && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Activity) =>
            {
                self.load_page(self.page, cx);
            }
            _ => {}
        }
    }

    pub fn select_filter(&mut self, filter: ActivityFilterTab, cx: &mut Context<Self>) {
        if self.filter == filter && !self.events.is_empty() { return; }
        self.events.clear();
        (self.filter, self.page, self.next_page, self.error) = (filter, 1, None, None);
        self.load_page(1, cx);
    }

    pub(super) fn load_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep, filter) = (st.host_epoch, tab.project_epoch, self.filter);
        self.req_seq = self.req_seq.wrapping_add(1);
        let seq = self.req_seq;
        (self.loading, self.error, self.page) = (true, None, page.max(1));
        cx.notify();
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                client.project_events_page(project.id, filter, page, ACTIVITY_PER_PAGE)
                    .await.map_err(|e| e.api_message())
            }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if v.req_seq != seq || cur.host_epoch != h_ep
                    || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep)
                {
                    return;
                }
                v.loading = false;
                match res {
                    Ok(Ok(pg)) => {
                        (v.events, v.page, v.next_page, v.last_loaded_at) =
                            (pg.items, pg.page, pg.next_page, Some(Instant::now()));
                    }
                    Ok(Err(err)) | Err(err) => v.error = Some(err),
                }
                cx.notify();
            });
        }));
    }
}
