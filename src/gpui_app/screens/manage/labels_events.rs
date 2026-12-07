use std::time::Instant;

use gpui_kit::{Context, Window};

use crate::gitlab::LabelTab;
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::state::{AppEvent, LabelFormBreadcrumb, ScreenCommand, SWR_REVALIDATE_AGE};
use super::labels::LabelsView;
use super::labels_model::labels_web_url;

impl LabelsView {
    pub(super) fn sync_web_url(&self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        self.state.update(cx, |s, _| {
            if let Some(tab) = s.tab_mut(tab_id) {
                tab.summary.active_web_url = tab.project.as_ref().and_then(|p| labels_web_url(&p.web_url));
            }
        });
    }

    pub(super) fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.req_seq = self.req_seq.wrapping_add(1);
        (self.load_task, self.mutation_task, self.form, self.loading, self.error) = (None, None, None, false, None);
        (self.last_loaded_at, self.dirty, self.open_row_menu, self.sort_menu_open) = (None, false, None, false);
        self.labels.clear();
        self.query.clear();
        self.search_input.update(cx, |i, cx| i.set_value("", window, cx));
        self.active_tab = LabelTab::Active;
        self.sync_label_form_breadcrumb(None, cx);
        cx.notify();
    }

    pub(super) fn apply_command(&mut self, cmd: ScreenCommand, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            ScreenCommand::ShowLabelsList => self.close_label_form(cx),
            ScreenCommand::NewLabel => self.open_new_label_form(window, cx),
            _ => {}
        }
    }

    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => self.reset(window, cx),
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.reset(window, cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Labels) {
                    self.sync_web_url(cx);
                    self.load_labels(cx);
                }
            }
            AppEvent::TabPermissionsChanged { tab_id } if *tab_id == self.tab_id => {
                let can_manage = self.state.read(cx).tab(self.tab_id)
                    .is_some_and(|t| t.project_permissions.can_manage_labels());
                if !can_manage && self.form.is_some() { self.close_label_form(cx); }
                cx.notify();
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == self.tab_id => {
                if *screen == Screen::Labels {
                    if let Some(f) = &self.form {
                        let mode = match f.editing_id {
                            Some(_) => LabelFormBreadcrumb::Edit(f.initial.title.clone()),
                            None => LabelFormBreadcrumb::New,
                        };
                        self.sync_label_form_breadcrumb(Some(mode), cx);
                    }
                    self.maybe_revalidate(cx);
                } else {
                    self.open_row_menu = None;
                    self.sort_menu_open = false;
                    if self.form.is_some() { self.sync_label_form_breadcrumb(None, cx); }
                }
            }
            AppEvent::TabActiveChanged { tab_id, active: true } if *tab_id == self.tab_id => {
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Labels) {
                    self.maybe_revalidate(cx);
                }
            }
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } if scope.manage_labels => {
                let st = self.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(self.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    self.dirty = true;
                    if st.is_tab_screen_active(self.tab_id, Screen::Labels) && !self.loading {
                        self.dirty = false;
                        self.load_labels(cx);
                    }
                }
            }
            AppEvent::TabCommand { tab_id, cmd } if *tab_id == self.tab_id => match cmd {
                ScreenCommand::Refresh if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Labels) => {
                    self.load_labels(cx);
                }
                ScreenCommand::ShowLabelsList | ScreenCommand::NewLabel => {
                    if let Some(q) = self.state.update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Labels)) {
                        self.apply_command(q, window, cx);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn maybe_revalidate(&mut self, cx: &mut Context<Self>) {
        self.sync_web_url(cx);
        if self.loading { return; }
        let stale = self.last_loaded_at.is_none_or(|t| t.elapsed() >= SWR_REVALIDATE_AGE);
        if self.labels.is_empty() || self.dirty || stale {
            self.dirty = false;
            self.load_labels(cx);
        }
    }

    pub(super) fn load_labels(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep, archived) = (st.host_epoch, tab.project_epoch, self.active_tab == LabelTab::Archived);
        self.req_seq = self.req_seq.wrapping_add(1);
        let seq = self.req_seq;
        (self.loading, self.error, self.open_row_menu) = (true, None, None);
        cx.notify();
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                client.project_labels(project.id, archived).await.map_err(|e| e.api_message())
            }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if v.req_seq != seq || cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) {
                    return;
                }
                v.loading = false;
                match res {
                    Ok(Ok(items)) => { v.labels = items; v.last_loaded_at = Some(Instant::now()); }
                    Ok(Err(err)) | Err(err) => v.error = Some(err),
                }
                cx.notify();
            });
        }));
    }
}
