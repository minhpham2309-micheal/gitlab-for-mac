use gpui_kit::{Context, Window};

use crate::gitlab::repo_tree_util::detect_special_files;
use crate::gitlab::{ProjectOverviewCounts, RepoBlobKind, RepoTreeEntry, SpecialRepoFiles};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::repo_cache::RepoCache;
use super::super::super::state::{AppEvent, ScreenCommand};
use super::ProjectOverviewView;

impl ProjectOverviewView {
    pub(super) fn handle_app_event(&mut self, ev: &AppEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            AppEvent::HostChanged { .. } => {
                self.ref_switcher.reset(window, cx);
                self.reset_for_project(cx);
            }
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == self.tab_id => {
                self.ref_switcher.reset(window, cx);
                self.reset_for_project(cx);
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::ProjectOverview) {
                    self.load_all(false, cx);
                }
            }
            AppEvent::TabScreenChanged { tab_id, screen }
                if *tab_id == self.tab_id && *screen == Screen::ProjectOverview =>
            {
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::ProjectOverview)
                    && self.entries.is_empty() && !self.tree_loading
                {
                    self.load_all(false, cx);
                }
            }
            AppEvent::TabActiveChanged { tab_id, active: true } if *tab_id == self.tab_id => {
                if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::ProjectOverview)
                    && self.entries.is_empty() && !self.tree_loading
                {
                    self.load_all(false, cx);
                }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::Refresh }
                if *tab_id == self.tab_id
                    && self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::ProjectOverview) =>
            {
                self.load_all(true, cx);
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::OpenOverviewRef { .. } }
                if *tab_id == self.tab_id =>
            {
                if let Some(ScreenCommand::OpenOverviewRef { git_ref, path }) = self
                    .state
                    .update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::ProjectOverview))
                {
                    if self.detail.is_none() && self.meta_task.is_none() {
                        self.load_project_meta(false, cx);
                    }
                    self.apply_open_overview_ref(git_ref, path, cx);
                }
            }
            AppEvent::TabPermissionsChanged { tab_id } if *tab_id == self.tab_id => cx.notify(),
            _ => {}
        }
    }

    pub(super) fn bootstrap_on_mount(&mut self, cx: &mut Context<Self>) {
        if !self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::ProjectOverview) {
            return;
        }
        if let Some(ScreenCommand::OpenOverviewRef { git_ref, path }) = self
            .state
            .update(cx, |s, _| s.take_pending_command(self.tab_id, Screen::ProjectOverview))
        {
            self.load_project_meta(false, cx);
            self.apply_open_overview_ref(git_ref, path, cx);
            return;
        }
        if self.entries.is_empty() && !self.tree_loading {
            self.load_all(false, cx);
        }
    }

    fn apply_open_overview_ref(&mut self, git_ref: String, path: String, cx: &mut Context<Self>) {
        if self.current_ref != git_ref || self.current_path != path || self.entries.is_empty() {
            self.current_ref = git_ref;
            self.current_path = path;
            self.load_directory(false, cx);
        }
    }

    pub(super) fn reset_for_project(&mut self, cx: &mut Context<Self>) {
        self.meta_task = None;
        self.tree_task = None;
        self.hydrate_task = None;
        self.commit_task = None;
        self.readme_task = None;
        self.star_task = None;
        self.current_ref = self
            .state
            .read(cx)
            .tab(self.tab_id)
            .map(|t| t.current_ref_or_default())
            .unwrap_or_else(|| "main".into());
        self.current_path.clear();
        self.detail = None;
        self.languages.clear();
        self.counts = ProjectOverviewCounts::default();
        self.branches.clear();
        self.tags.clear();
        self.entries.clear();
        self.root_special = SpecialRepoFiles::default();
        self.latest_commit = None;
        self.commit_loading = false;
        self.readme_entry = None;
        self.readme_text = None;
        self.commit_expanded = false;
        self.starred = false;
        self.tree_loading = false;
        self.commits_loading = false;
        self.server_supports_commits = true;
        cx.notify();
    }

    pub(super) fn load_latest_commit(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep, r_ep) = (st.host_epoch, tab.project_epoch, self.ref_epoch);
        let (git_ref, path) = (self.current_ref.clone(), self.current_path.clone());
        self.latest_commit = None;
        self.commit_loading = true;
        self.commit_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                let path_opt = (!path.is_empty()).then_some(path.as_str());
                let list = client.repo_commits(project.id, &git_ref, path_opt, 1, 1).await.ok()?;
                let head = list.into_iter().next()?;
                Some(client.repo_commit_detail(project.id, &head.id).await.unwrap_or(head))
            })
            .await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || v.ref_epoch != r_ep { return; }
                v.commit_loading = false;
                v.latest_commit = res.ok().flatten();
                cx.notify();
            });
        }));
    }

    pub(super) fn prefetch_readme(&mut self, cx: &mut Context<Self>) {
        let special = detect_special_files(
            &self.entries,
            self.detail.as_ref().and_then(|d| d.ci_config_path.as_deref()),
        );
        let Some(readme) = special.readme else { return; };
        self.readme_entry = Some(readme.clone());
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let origin = client.origin().ascii_serialization();
        let cache = cx.try_global::<RepoCache>().cloned();
        let cache_gen = cache.as_ref().map(RepoCache::generation).unwrap_or(0);
        if let Some(blob) = cache.as_ref().and_then(|c| c.get_blob(&origin, project.id, &readme.id)) {
            if let RepoBlobKind::Text(txt) = blob.kind { self.readme_text = Some(txt); }
            return;
        }
        let (h_ep, p_ep, r_ep) = (st.host_epoch, tab.project_epoch, self.ref_epoch);
        self.readme_task = Some(cx.spawn(async move |this, cx| {
            let (sha, path) = (readme.id.clone(), readme.path.clone());
            let res = spawn_tokio(async move { client.repo_blob_raw(project.id, &sha, &path).await.ok() }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || v.ref_epoch != r_ep { return; }
                if let Ok(Some(blob)) = res {
                    if let Some(c) = cache.as_ref() { c.insert_blob(cache_gen, &origin, project.id, &readme.id, blob.clone()); }
                    if let RepoBlobKind::Text(txt) = blob.kind { v.readme_text = Some(txt); }
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn refresh_special_files(&mut self) {
        if self.current_path.is_empty() {
            self.root_special = detect_special_files(
                &self.entries,
                self.detail.as_ref().and_then(|d| d.ci_config_path.as_deref()),
            );
        }
    }

    pub fn open_file(&self, entry: &RepoTreeEntry, cx: &mut Context<Self>) {
        let Some(pid) = self.state.read(cx).tab(self.tab_id).and_then(|t| t.project_id()) else { return; };
        let (git_ref, path, sha) = (Some(self.current_ref.clone()), entry.path.clone(), Some(entry.id.clone()));
        self.state.update(cx, |s, cx| s.open_repo_file(pid, git_ref, path, sha, None, cx));
    }

    pub fn toggle_star(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let prev_stars = self.detail.as_ref().map(|d| d.star_count);
        let want_star = !self.starred;
        self.starred = want_star;
        if let Some(d) = self.detail.as_mut() {
            d.star_count = if want_star { d.star_count.saturating_add(1) } else { d.star_count.saturating_sub(1) };
        }
        cx.notify();
        self.star_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                if want_star { client.star_project(project.id).await } else { client.unstar_project(project.id).await }
                    .map_err(|e| e.to_string())
            })
            .await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                match res {
                    Ok(Ok(detail)) => v.detail = Some(detail),
                    Ok(Err(err)) | Err(err) => {
                        v.starred = !want_star;
                        if let (Some(d), Some(old)) = (v.detail.as_mut(), prev_stars) { d.star_count = old; }
                        v.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx));
                    }
                }
                cx.notify();
            });
        }));
    }
}
