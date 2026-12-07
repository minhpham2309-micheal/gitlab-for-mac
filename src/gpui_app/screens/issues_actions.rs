use gpui_kit::{Context, Window};

use crate::gitlab::Issue;
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::confirm::{open_destructive_confirm, DestructiveConfirm};
use super::super::state::{AppEvent, ScreenCommand};
use super::issues::IssuesView;

impl IssuesView {
    pub(super) fn bootstrap_on_mount(&mut self, cx: &mut Context<Self>) {
        if !self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Issues) { return; }
        if let Some(ScreenCommand::OpenIssue { project_id, iid }) =
            self.state.update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Issues))
            && (project_id == 0 || self.state.read(cx).tab(self.tab_id).and_then(|t| t.project_id()) == Some(project_id))
        {
            self.open_issue_by_iid(iid, cx);
            return;
        }
        self.maybe_revalidate_on_activate(cx);
    }

    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => { self.stop_issues_realtime(); self.reset_for_project(cx); }
            AppEvent::RealtimeChanged => self.sync_issues_realtime(cx),
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } => {
                let st = self.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(self.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    self.on_issues_invalidated(*scope, cx);
                }
            }
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.stop_issues_realtime();
                self.reset_for_project(cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Issues) {
                    self.sync_issues_realtime(cx);
                    self.load_list(cx);
                }
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == self.tab_id => {
                if *screen == Screen::Issues && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Issues) {
                    self.maybe_revalidate_on_activate(cx);
                } else {
                    self.stop_issues_realtime();
                }
            }
            AppEvent::TabActiveChanged { tab_id, active } if *tab_id == self.tab_id => {
                if *active && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Issues) {
                    self.maybe_revalidate_on_activate(cx);
                } else {
                    self.stop_issues_realtime();
                }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::Refresh }
                if *tab_id == self.tab_id && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Issues) =>
            {
                self.load_list(cx);
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::OpenIssue { .. } } if *tab_id == self.tab_id => {
                if let Some(ScreenCommand::OpenIssue { project_id, iid }) =
                    self.state.update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Issues))
                    && (project_id == 0 || self.state.read(cx).tab(self.tab_id).and_then(|t| t.project_id()) == Some(project_id))
                {
                    self.open_issue_by_iid(iid, cx);
                }
            }
            AppEvent::TabPermissionsChanged { tab_id } if *tab_id == self.tab_id => cx.notify(),
            _ => {}
        }
    }

    fn reset_for_project(&mut self, cx: &mut Context<Self>) {
        (self.list_task, self.notes_task, self.detail_task, self.ns_task) = (None, None, None, None);
        (self.selected, self.pending_iid, self.namespace_gid, self.ns_attempted) = (None, None, None, false);
        (self.last_loaded_at, self.dirty, self.rt_dirty_flags) = (None, false, 0);
        self.issues.clear();
        self.notes.clear();
        cx.notify();
    }

    fn open_issue_by_iid(&mut self, iid: u64, cx: &mut Context<Self>) {
        if let Some(found) = self.issues.iter().find(|i| i.iid == iid).cloned() {
            self.select_issue(found, cx);
        } else {
            self.pending_iid = Some(iid);
            self.load_list(cx);
        }
    }

    pub(crate) fn load_list(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let api_state = self.filter.api_state().to_string();
        self.list_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                client.issues_by_state(project.id, &api_state).await.map_err(|e| e.to_string())
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                let cur = view.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                view.list_task = None;
                match res {
                    Ok(Ok(items)) => {
                        view.issues = items;
                        view.last_loaded_at = Some(std::time::Instant::now());
                        if let Some(iid) = view.pending_iid.take() {
                            if let Some(found) = view.issues.iter().find(|i| i.iid == iid).cloned() { view.select_issue(found, cx); }
                            else { view.fetch_issue_detail_fallback(iid, cx); }
                        }
                    }
                    Ok(Err(err)) | Err(err) => {
                        view.pending_iid = None;
                        view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx));
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(crate) fn select_issue(&mut self, issue: Issue, cx: &mut Context<Self>) {
        let (tab_id, iid) = (self.tab_id, issue.iid);
        (self.selected, self.pending_iid) = (Some(issue.clone()), None);
        self.notes.clear();
        self.sync_issues_realtime(cx);
        self.state.update(cx, |s, cx| {
            if let Some(tab) = s.tab_mut(tab_id) { tab.summary.active_web_url = Some(issue.web_url.clone()); }
            s.record_issue_detail_for_tab(tab_id, iid, cx);
        });
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.notes_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                client.issue_notes(project.id, iid).await.map_err(|e| e.to_string())
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                let cur = view.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                if view.selected.as_ref().is_some_and(|i| i.iid == iid) {
                    match res {
                        Ok(Ok(notes)) => view.notes = notes,
                        Ok(Err(err)) | Err(err) => view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(crate) fn post_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let body = self.comment_input.read(cx).value().trim().to_string();
        if body.is_empty() { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        if !tab.project_permissions.can_comment() { return; }
        let (Some(issue), Some(client), Some(project)) =
            (self.selected.clone(), st.gitlab.clone(), tab.project.clone())
        else { return; };
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, issue.iid);
        self.comment_input.update(cx, |i, cx| i.set_value("", window, cx));
        self.notes_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                client.create_issue_note(project.id, iid, &body).await.map_err(|e| e.to_string())
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                let cur = view.state.read(cx);
                if cur.host_epoch != h_ep
                    || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep)
                    || view.selected.as_ref().map(|i| i.iid) != Some(iid)
                {
                    return;
                }
                match res {
                    Ok(Ok(note)) => view.notes.push(note),
                    Ok(Err(err)) | Err(err) => view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
                cx.notify();
            });
        }));
    }

    pub(crate) fn close_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(issue), Some(client), Some(project)) =
            (self.selected.clone(), st.gitlab.clone(), tab.project.clone())
        else { return; };
        let me_id = st.current_user.as_ref().map(|u| u.id);
        let is_author = me_id.is_some() && issue.author.as_ref().map(|a| a.id) == me_id;
        if !tab.project_permissions.can_manage_issue(is_author) { return; }
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, issue.iid);
        let host = st.active_host.as_ref().map(|h| h.hostname.clone()).unwrap_or_default();
        let weak = cx.entity().downgrade();
        open_destructive_confirm(
            DestructiveConfirm {
                title: "Close issue".into(), action_label: "Close issue".into(), host,
                project: project.path_with_namespace.clone(),
                target: format!("#{} {}", issue.iid, issue.title), detail: format!("Close issue #{}?", issue.iid),
            },
            move |_, cx| {
                let client = client.clone();
                let _ = weak.update(cx, |view, cx| {
                    let cur = view.state.read(cx);
                    if !cur.is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::Issues)
                        || !cur.tab(tab_id).is_some_and(|t| t.project_permissions.can_manage_issue(is_author))
                        || view.selected.as_ref().map(|i| i.iid) != Some(iid)
                    { return; }
                    view.notes_task = Some(cx.spawn(async move |this, cx| {
                        let res = spawn_tokio(async move {
                            client.close_issue(project.id, iid).await.map_err(|e| e.to_string())
                        })
                        .await;
                        let _ = this.update(cx, |v, cx| {
                            let cur = v.state.read(cx);
                            if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                            match res {
                                Ok(Ok(closed)) => {
                                    v.selected = Some(closed);
                                    v.state.update(cx, |s, cx| s.notify_project_changed(project.id, super::super::state::ProjectInvalidation::AFTER_ISSUE_MUTATION, cx));
                                    v.load_list(cx);
                                }
                                Ok(Err(err)) | Err(err) => v.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                            }
                        });
                    }));
                });
            },
            window,
            cx,
        );
    }
}
