use gpui_kit::Context;

use crate::accounts;
use crate::config::{self, GlabConfig};
use crate::gitlab::GitLab;
use crate::prefs::{self, Prefs};
use crate::runtime::spawn_tokio;

use super::state::AppState;
use super::state_types::AppEvent;
use super::tabs::TabId;

impl AppState {
    pub fn update_prefs(&mut self, f: impl FnOnce(&mut Prefs), cx: &mut Context<Self>) -> Prefs {
        let prev_rt = self.prefs.realtime_updates();
        f(&mut self.prefs);
        self.theme_dark = self.prefs.is_dark();
        self.sidebar_collapsed = self.prefs.sidebar_collapsed;
        self.save_prefs();
        if prev_rt != self.prefs.realtime_updates() {
            self.sync_realtime_hub(cx);
        }
        cx.emit(AppEvent::PrefsChanged);
        cx.notify();
        self.prefs.clone()
    }

    pub fn step_ui_font_size(&mut self, delta: i16, cx: &mut Context<Self>) -> Prefs {
        let cur = self.prefs.ui_font_size() as i16;
        let next = (cur + delta)
            .clamp(prefs::MIN_UI_FONT_SIZE as i16, prefs::MAX_UI_FONT_SIZE as i16)
            as u16;
        let prefs = self.update_prefs(|p| p.ui_font_size = Some(next), cx);
        self.status = format!("UI font size: {next}px");
        prefs
    }

    pub fn reset_ui_font_size(&mut self, cx: &mut Context<Self>) -> Prefs {
        let prefs = self.update_prefs(|p| p.ui_font_size = Some(prefs::DEFAULT_UI_FONT_SIZE), cx);
        self.status = format!("UI font size: {}px", prefs::DEFAULT_UI_FONT_SIZE);
        prefs
    }

    pub fn boot(cx: &mut Context<Self>) -> Self {
        let prefs = prefs::load();
        let discovered = accounts::discover_all();
        let default_host = config::load().ok().and_then(|c| c.default_host);
        let cfg = GlabConfig {
            default_host,
            hosts: discovered.merged.clone(),
        };

        let active = if prefs.is_signed_in() {
            config::pick_host(&cfg, prefs.host.as_deref())
        } else {
            None
        };

        let status = if active.is_some() {
            "Connecting…"
        } else {
            "Sign in to GitLab"
        };
        let mut state = Self::from_parts(discovered.merged, active.clone(), Vec::new(), prefs, status);
        state.auth.saved_hosts = discovered.saved;
        state.auth.glab_hosts = discovered.glab;
        state.persist_prefs = true;
        state.offline_mode = false;
        if let Some(host) = active {
            match GitLab::new(host.clone()) {
                Ok(client) => {
                    state.status = format!("Signed in on {}", client.host());
                    state.gitlab = Some(client);
                    state.rebuild_realtime_hub_silent();
                    state.restore_host_tabs_for(&host, cx);
                    state.refresh_host_data(cx);
                }
                Err(err) => {
                    state.active_host = None;
                    state.auth.error = Some(err.to_string());
                    state.status = err.to_string();
                }
            }
        }
        state.maybe_auto_check_updates(cx);
        state
    }

    pub fn refresh_todos_count(&mut self, cx: &mut Context<Self>) {
        if self.offline_mode {
            return;
        }
        let Some(client) = self.gitlab.clone() else {
            return;
        };
        let host_epoch = self.host_epoch;
        self.todos_task = Some(cx.spawn(async move |this, cx| {
            let fetched = spawn_tokio(async move {
                client.fetch_total_count("/todos?state=pending").await.ok().flatten()
            })
            .await;
            let _ = this.update(cx, |state, cx| {
                if state.host_epoch != host_epoch {
                    return;
                }
                if let Ok(todos) = fetched {
                    state.todos_count = todos;
                    cx.notify();
                }
            });
        }));
    }

    pub fn refresh_tab_counts(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        if self.offline_mode {
            return;
        }
        let Some(client) = self.gitlab.clone() else {
            return;
        };
        let Some((project_epoch, project_id)) = self
            .tab(tab_id)
            .and_then(|t| t.project.as_ref().map(|p| (t.project_epoch, p.id)))
        else {
            return;
        };
        let host_epoch = self.host_epoch;
        let task = cx.spawn(async move |this, cx| {
            let fetched = spawn_tokio(async move {
                let mrs_path = format!("/projects/{project_id}/merge_requests?state=opened");
                let issues_path = format!("/projects/{project_id}/issues?state=opened");
                let mrs_fut = client.fetch_total_count(&mrs_path);
                let issues_fut = client.fetch_total_count(&issues_path);
                let perms_fut = client.project_permissions(project_id);
                let (mrs, issues, perms) = tokio::join!(mrs_fut, issues_fut, perms_fut);
                (mrs.ok().flatten(), issues.ok().flatten(), perms.ok())
            })
            .await;
            let _ = this.update(cx, |state, cx| {
                if state.host_epoch != host_epoch {
                    return;
                }
                let Ok((open_mrs, open_issues, perms)) = fetched else {
                    return;
                };
                let Some(tab) = state.tab_mut(tab_id).filter(|t| t.project_epoch == project_epoch) else {
                    return;
                };
                tab.counts.open_mrs = open_mrs;
                tab.counts.open_issues = open_issues;
                if let Some(p) = perms {
                    state.set_project_permissions_for_tab(tab_id, p, cx);
                }
                cx.notify();
            });
        });
        if let Some(tab) = self.tab_mut(tab_id) {
            tab.counts_task = Some(task);
        }
    }

    pub fn refresh_host_data(&mut self, cx: &mut Context<Self>) {
        if self.offline_mode {
            return;
        }
        let Some(client) = self.gitlab.clone() else {
            return;
        };
        let epoch = self.host_epoch;
        self.busy = true;
        self.host_load_task = Some(cx.spawn(async move |this, cx| {
            let fetched = spawn_tokio(async move {
                let (user_res, projects_res) =
                    tokio::join!(client.current_user(), client.projects());
                (
                    user_res.map_err(|e| e.to_string()),
                    projects_res.map_err(|e| e.to_string()),
                )
            })
            .await;
            let _ = this.update(cx, |state, cx| {
                if state.host_epoch != epoch {
                    return;
                }
                state.busy = false;
                match fetched {
                    Ok((user_res, projects_res)) => {
                        if let Ok(user) = user_res {
                            state.status = format!("Signed in as @{}", user.username);
                            state.current_user = Some(user);
                            state.sync_user_realtime(cx);
                        }
                        match projects_res {
                            Ok(projects) => {
                                state.projects = projects;
                                state.hydrate_restored_tabs_from_projects(cx);
                                let has_host_tabs = state.active_host.as_ref().is_some_and(|h| {
                                    state.prefs.host_tabs.contains_key(&crate::prefs::host_session_key(h))
                                });
                                if !has_host_tabs
                                    && state.tabs.len() == 1
                                    && state.tabs[0].is_blank_launcher()
                                    && let Some(saved) = state.prefs.project.clone()
                                    && let Some(found) = state
                                        .projects
                                        .iter()
                                        .find(|p| p.path_with_namespace == saved)
                                        .cloned()
                                {
                                    state.select_project(found, cx);
                                }
                                state.refresh_todos_count(cx);
                                if state.active_tab().project.is_some() && state.active_tab().counts_task.is_none() {
                                    state.refresh_tab_counts(state.active_tab_id, cx);
                                }
                            }
                            Err(err) => state.status = err,
                        }
                    }
                    Err(err) => state.status = err,
                }
                cx.notify();
            });
        }));
    }
}
