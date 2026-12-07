use std::time::Instant;

use gpui_kit::{Context, Window};

use crate::gitlab::MemberTab;
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::state::{AppEvent, ScreenCommand, SWR_REVALIDATE_AGE};
use super::members::MembersView;
use super::members_model::members_web_url;

impl MembersView {
    pub(super) fn sync_web_url(&self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        self.state.update(cx, |s, _| {
            if let Some(tab) = s.tab_mut(tab_id) {
                tab.summary.active_web_url = tab.project.as_ref().and_then(|p| members_web_url(&p.web_url));
            }
        });
    }

    fn dismiss_transient_ui(&mut self) {
        self.clear_active_editor();
        self.clear_invite_modal();
        (self.open_row_menu, self.sort_menu_open) = (None, false);
    }

    pub(super) fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.req_seq = self.req_seq.wrapping_add(1);
        self.dismiss_transient_ui();
        (self.load_task, self.access_req_task, self.mutation_task, self.loading, self.error, self.degraded_to_rest) =
            (None, None, None, false, None, false);
        (self.last_loaded_at, self.dirty, self.page, self.active_tab) = (None, false, 1, MemberTab::Members);
        self.members.clear(); self.shared_groups.clear(); self.access_requests.clear();
        self.filter_state.update(cx, |fs, _| fs.clear());
        self.filter_input.update(cx, |i, cx| i.set_value("", window, cx));
        cx.notify();
    }

    fn clamp_active_tab(&mut self, can_manage: bool) {
        if (self.active_tab == MemberTab::Groups && self.shared_groups.is_empty() && !can_manage)
            || (self.active_tab == MemberTab::AccessRequests && (!can_manage || (self.access_requests.is_empty() && !self.loading)))
        {
            self.active_tab = MemberTab::Members;
        }
    }

    pub(super) fn maybe_revalidate(&mut self, cx: &mut Context<Self>) {
        self.sync_web_url(cx);
        if self.loading { return; }
        let stale = self.last_loaded_at.is_none_or(|t| t.elapsed() >= SWR_REVALIDATE_AGE);
        if self.members.is_empty() || self.dirty || stale {
            self.dirty = false;
            self.load_all(false, cx);
        }
    }

    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => self.reset(window, cx),
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.reset(window, cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Members) {
                    self.sync_web_url(cx);
                    self.load_all(false, cx);
                }
            }
            AppEvent::TabPermissionsChanged { tab_id } if *tab_id == self.tab_id => {
                self.clear_active_editor();
                self.clear_invite_modal();
                let can_manage = self.state.read(cx).tab(self.tab_id)
                    .is_some_and(|t| t.project_permissions.can_manage_members());
                if can_manage && self.access_requests.is_empty() && self.access_req_task.is_none() {
                    self.load_access_requests(cx);
                } else if !can_manage {
                    self.access_requests.clear();
                }
                self.clamp_active_tab(can_manage);
                cx.notify();
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == self.tab_id => {
                if *screen == Screen::Members {
                    self.maybe_revalidate(cx);
                } else {
                    self.dismiss_transient_ui();
                }
            }
            AppEvent::TabActiveChanged { tab_id, active } if *tab_id == self.tab_id => {
                if *active && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Members) {
                    self.maybe_revalidate(cx);
                } else if !*active {
                    self.dismiss_transient_ui();
                }
            }
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } if scope.manage_members => {
                let st = self.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(self.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    self.dirty = true;
                    if st.is_tab_screen_active(self.tab_id, Screen::Members) && !self.loading {
                        self.dirty = false;
                        self.load_all(false, cx);
                    }
                }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::Refresh }
                if *tab_id == self.tab_id && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Members) =>
            {
                self.load_all(true, cx);
            }
            _ => {}
        }
    }

    pub(super) fn load_all(&mut self, explicit_refresh: bool, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let (offline, perms_loaded, can_manage, client, project, h_ep, p_ep) = {
            let st = self.state.read(cx);
            let Some(tab) = st.tab(tab_id) else { return; };
            (st.offline_mode, tab.project_permissions.loaded, tab.project_permissions.can_manage_members(), st.gitlab.clone(), tab.project.clone(), st.host_epoch, tab.project_epoch)
        };
        if offline { return; }
        if explicit_refresh && !perms_loaded {
            self.state.update(cx, |s, cx| s.refresh_tab_counts(tab_id, cx));
        }
        let (Some(client), Some(project)) = (client, project) else { return; };
        self.req_seq = self.req_seq.wrapping_add(1);
        let seq = self.req_seq;
        self.clear_active_editor();
        (self.loading, self.error, self.open_row_menu) = (true, None, None);
        cx.notify();

        let full_path = project.path_with_namespace.clone();
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                let members_fut = client.project_members_rich(project.id, &full_path);
                let detail_fut = client.project_detail(project.id);
                let reqs_fut = async {
                    if can_manage { client.project_access_requests(project.id).await.ok() } else { None }
                };
                let (m_res, d_res, r_opt) = tokio::join!(members_fut, detail_fut, reqs_fut);
                let loaded = m_res.map_err(|e| e.api_message())?;
                let groups = d_res.map(|d| d.shared_with_groups).unwrap_or_default();
                Ok::<_, String>((loaded, groups, r_opt))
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
                    Ok(Ok((loaded, groups, reqs))) => {
                        v.members = loaded.members;
                        v.degraded_to_rest = loaded.degraded_to_rest;
                        v.shared_groups = groups;
                        if let Some(r) = reqs { v.access_requests = r; }
                        v.last_loaded_at = Some(Instant::now());
                        let can_m = v.state.read(cx).tab(tab_id).is_some_and(|t| t.project_permissions.can_manage_members());
                        v.clamp_active_tab(can_m);
                    }
                    Ok(Err(err)) | Err(err) => v.error = Some(err),
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn load_access_requests(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        if !tab.project_permissions.can_manage_members() { return; }
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.access_req_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move { client.project_access_requests(project.id).await.ok() }).await;
            let _ = this.update(cx, |v, cx| {
                v.access_req_task = None;
                let cur = v.state.read(cx);
                if cur.host_epoch == h_ep && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep)
                    && let Ok(Some(reqs)) = res
                {
                    v.access_requests = reqs;
                    cx.notify();
                }
            });
        }));
    }
}
