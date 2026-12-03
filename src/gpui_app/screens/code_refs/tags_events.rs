use std::time::Instant;

use gpui_kit::{Context, Window};

use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::state::{AppEvent, ScreenCommand, SWR_REVALIDATE_AGE};
use super::tags::TagsView;

impl TagsView {
    pub(super) fn bootstrap_on_mount(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Tags) { return; }
        if let Some(cmd) = self.state.update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Tags)) {
            self.apply_screen_command(cmd, window, cx);
        }
        self.revalidate(cx);
    }

    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => self.reset(cx),
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } if scope.repo || scope.pipelines || scope.releases => {
                let st = self.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(self.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    self.dirty = true;
                    if st.is_tab_screen_active(self.tab_id, Screen::Tags) { self.revalidate(cx); }
                }
            }
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.reset(cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Tags) { self.load(cx); }
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == self.tab_id && *screen == Screen::Tags => {
                self.sync_summary(cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Tags) { self.revalidate(cx); }
            }
            AppEvent::TabActiveChanged { tab_id, active: true } if *tab_id == self.tab_id => {
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Tags) { self.revalidate(cx); }
            }
            AppEvent::TabPermissionsChanged { tab_id } if *tab_id == self.tab_id => {
                if self.new_form.is_some() && !self.can_create_tag(cx) {
                    self.cancel_new_tag(cx);
                } else {
                    cx.notify();
                }
            }
            AppEvent::TabCommand { tab_id, cmd } if *tab_id == self.tab_id => match cmd {
                ScreenCommand::Refresh if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Tags) => {
                    self.load(cx);
                }
                ScreenCommand::NewTag { .. } | ScreenCommand::ShowTagsList => {
                    if let Some(pending) = self.state.update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::Tags)) {
                        self.apply_screen_command(pending, window, cx);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn apply_screen_command(&mut self, cmd: ScreenCommand, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            ScreenCommand::NewTag { from_ref } => self.open_new_tag_form(from_ref, window, cx),
            ScreenCommand::ShowTagsList => self.cancel_new_tag(cx),
            _ => {}
        }
    }

    pub(super) fn can_create_tag(&self, cx: &gpui_kit::App) -> bool {
        self.state.read(cx).tab(self.tab_id).is_some_and(|t| t.project_permissions.can_push_code())
    }

    pub(super) fn sync_summary(&self, cx: &mut Context<Self>) {
        let (tab_id, creating) = (self.tab_id, self.new_form.is_some());
        self.state.update(cx, |s, cx| {
            let Some(tab) = s.tab_mut(tab_id) else { return; };
            tab.summary.creating_tag = creating;
            if tab.screen == Screen::Tags
                && let Some(web) = tab.project.as_ref().map(|p| p.web_url.as_str()).filter(|u| !u.is_empty())
            {
                let base = web.trim_end_matches('/');
                tab.summary.active_web_url = Some(if creating { format!("{base}/-/tags/new") } else { format!("{base}/-/tags") });
            }
            cx.notify();
        });
    }

    pub(super) fn revalidate(&mut self, cx: &mut Context<Self>) {
        if self.loading { return; }
        if self.tags.is_empty() || self.dirty || self.last_loaded_at.is_none_or(|t| t.elapsed() >= SWR_REVALIDATE_AGE) {
            self.dirty = false;
            self.load(cx);
        }
    }

    pub(super) fn reset(&mut self, cx: &mut Context<Self>) {
        (self.task, self.branches_task, self.create_task, self.commit_lookup_task) = (None, None, None, None);
        (self.loading, self.last_loaded_at, self.dirty, self.new_form) = (false, None, false, None);
        self.manage.reset();
        self.tags.clear();
        self.branches.clear();
        self.pipelines.clear();
        self.sync_summary(cx);
        cx.notify();
    }

    pub(super) fn load_branches(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.branches_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move { client.branches(project.id).await.map_err(|e| e.to_string()) }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                match res {
                    Ok(Ok(branches)) => { v.branches = branches; cx.notify(); }
                    Ok(Err(err)) | Err(err) => v.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
            });
        }));
    }

    pub(super) fn load(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.loading = true;
        cx.notify();
        self.task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                let (tags, pipes, branches) = tokio::join!(
                    client.repo_tags(project.id),
                    client.pipelines(project.id),
                    client.branches(project.id),
                );
                tags.map(|t| (t, pipes.unwrap_or_default(), branches.ok())).map_err(|e| e.to_string())
            }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                v.loading = false;
                match res {
                    Ok(Ok((tags, pipes, branches))) => {
                        v.tags = tags;
                        v.pipelines = pipes;
                        if let Some(branches) = branches { v.branches = branches; }
                        v.last_loaded_at = Some(Instant::now());
                    }
                    Ok(Err(err)) | Err(err) => v.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
                cx.notify();
            });
        }));
    }
}
