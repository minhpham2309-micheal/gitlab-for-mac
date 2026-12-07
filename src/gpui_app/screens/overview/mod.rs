mod commit_banner;
pub mod file_icons;
mod file_table;
mod header;
mod info_panel;
mod loaders;
mod loaders_extra;
mod readme_card;
mod realtime;
mod toolbar;

use std::collections::HashMap;
use std::time::Instant;

use gpui_kit::{
    component::{
        input::{InputEvent, InputState},
    },
    div, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window,
};

use crate::gitlab::realtime::{RealtimeTopic, SubscriptionLease};
use crate::gitlab::{
    Branch, LanguageSlice, ProjectDetail, ProjectOverviewCounts, RepoCommit, RepoTag,
    RepoTreeEntry, SpecialRepoFiles,
};
use super::super::markdown::MarkdownProjectContext;
use super::super::pajamas::components::{GlEmptyState, GlEmptyStateMode};
use super::super::ref_switcher::RefSwitcherState;
use super::super::state::{AppEvent, AppState, TabId};
use self::commit_banner::render_commit_banner;
use self::file_table::render_file_table;
use self::header::render_project_header;
use self::info_panel::render_info_panel;
use self::readme_card::render_readme_card;
use self::toolbar::render_repo_toolbar;

pub struct ProjectOverviewView {
    pub(super) state: Entity<AppState>,
    pub(super) tab_id: TabId,
    pub(super) ref_switcher: RefSwitcherState,
    pub(super) current_ref: String,
    pub(super) current_path: String,
    pub(super) ref_epoch: u64,
    pub(super) detail: Option<ProjectDetail>,
    pub(super) languages: Vec<LanguageSlice>,
    pub(super) counts: ProjectOverviewCounts,
    pub(super) branches: Vec<Branch>,
    pub(super) tags: Vec<RepoTag>,
    pub(super) entries: Vec<RepoTreeEntry>,
    pub(super) root_special: SpecialRepoFiles,
    pub(super) latest_commit: Option<RepoCommit>,
    pub(super) commit_loading: bool,
    pub(super) commit_expanded: bool,
    pub(super) readme_entry: Option<RepoTreeEntry>,
    pub(super) readme_text: Option<String>,
    pub(super) tree_loading: bool,
    pub(super) commits_loading: bool,
    pub(super) server_supports_commits: bool,
    pub(super) starred: bool,
    pub(super) meta_task: Option<Task<()>>,
    pub(super) tree_task: Option<Task<()>>,
    pub(super) hydrate_task: Option<Task<()>>,
    pub(super) commit_task: Option<Task<()>>,
    pub(super) readme_task: Option<Task<()>>,
    pub(super) star_task: Option<Task<()>>,
    pub(super) rt_leases: HashMap<RealtimeTopic, SubscriptionLease>,
    pub(super) rt_task: Option<Task<()>>,
    pub(super) rt_debounce_task: Option<Task<()>>,
    pub(super) rt_dirty_repo: bool,
    pub(super) rt_dirty_commit: bool,
    pub(super) rt_last_resync: Option<Instant>,
    pub(super) last_loaded_at: Option<Instant>,
    pub(super) dirty_repo: bool,
    pub(super) dirty_commit: bool,
    _subs: Vec<Subscription>,
}

impl ProjectOverviewView {
    pub fn new(state: Entity<AppState>, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_ref = state
            .read(cx)
            .tab(tab_id)
            .map(|t| t.current_ref_or_default())
            .unwrap_or_else(|| "main".into());
        let ref_switcher = RefSwitcherState::new(window, cx);
        let sub_ref = cx.subscribe_in(&ref_switcher.search_input, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) { cx.notify(); }
        });
        let sub = cx.subscribe_in(&state, window, |this, _, ev: &AppEvent, window, cx| {
            this.handle_app_event(ev, window, cx);
        });
        cx.defer_in(window, |view, _, cx| view.bootstrap_on_mount(cx));
        Self {
            state, tab_id, ref_switcher, current_ref: initial_ref, current_path: String::new(), ref_epoch: 1,
            detail: None, languages: Vec::new(), counts: ProjectOverviewCounts::default(),
            branches: Vec::new(), tags: Vec::new(), entries: Vec::new(),
            root_special: SpecialRepoFiles::default(), latest_commit: None, commit_loading: false,
            commit_expanded: false, readme_entry: None, readme_text: None, tree_loading: false,
            commits_loading: false, server_supports_commits: true, starred: false,
            meta_task: None, tree_task: None, hydrate_task: None, commit_task: None,
            readme_task: None, star_task: None, rt_leases: HashMap::new(), rt_task: None,
            rt_debounce_task: None, rt_dirty_repo: false, rt_dirty_commit: false,
            rt_last_resync: None, last_loaded_at: None, dirty_repo: false, dirty_commit: false,
            _subs: vec![sub, sub_ref],
        }
    }

    pub fn current_ref(&self) -> &str { &self.current_ref }
    pub fn current_path(&self) -> &str { &self.current_path }
    pub fn latest_commit(&self) -> Option<&RepoCommit> { self.latest_commit.as_ref() }
    pub fn ref_search_input(&self) -> &Entity<InputState> { &self.ref_switcher.search_input }

    pub fn set_fixture_refs(&mut self, branches: Vec<Branch>, tags: Vec<RepoTag>, cx: &mut Context<Self>) {
        self.branches = branches;
        self.tags = tags;
        cx.notify();
    }

    pub fn set_fixture_tree(&mut self, entries: Vec<RepoTreeEntry>, supports_commits: bool, cx: &mut Context<Self>) {
        self.entries = entries;
        self.tree_loading = false;
        self.commits_loading = false;
        self.server_supports_commits = supports_commits;
        self.refresh_special_files();
        cx.notify();
    }

    pub(super) fn load_all(&mut self, force: bool, cx: &mut Context<Self>) {
        self.last_loaded_at = Some(Instant::now());
        self.load_project_meta(force, cx);
        self.load_directory(force, false, cx);
    }

    pub(super) fn load_all_silent(&mut self, cx: &mut Context<Self>) {
        self.last_loaded_at = Some(Instant::now());
        self.load_project_meta(true, cx);
        self.load_directory(true, true, cx);
    }

    pub(super) fn select_ref(&mut self, git_ref: String, cx: &mut Context<Self>) {
        if self.current_ref != git_ref {
            self.current_ref = git_ref.clone();
            self.current_path.clear();
            let tab_id = self.tab_id;
            self.state.update(cx, |s, cx| s.record_overview_dir_for_tab(tab_id, git_ref, String::new(), cx));
            self.load_directory(false, false, cx);
        }
    }

    pub(super) fn navigate_dir(&mut self, path: String, cx: &mut Context<Self>) {
        if self.current_path != path {
            self.current_path = path.clone();
            let (tab_id, git_ref) = (self.tab_id, self.current_ref.clone());
            self.state.update(cx, |s, cx| s.record_overview_dir_for_tab(tab_id, git_ref, path, cx));
            self.load_directory(false, false, cx);
        }
    }

    pub(super) fn toggle_commit_body(&mut self, cx: &mut Context<Self>) {
        self.commit_expanded = !self.commit_expanded;
        cx.notify();
    }

    pub(super) fn open_history(&mut self, cx: &mut Context<Self>) {
        let git_ref = Some(self.current_ref.clone());
        let path = (!self.current_path.is_empty()).then(|| self.current_path.clone());
        self.state.update(cx, |s, cx| s.open_commit_history(git_ref, path, None, cx));
    }
}

impl Render for ProjectOverviewView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (project, client, md_ctx) = {
            let st = self.state.read(cx);
            let proj = st.tab(self.tab_id).and_then(|t| t.project.clone());
            (proj, st.gitlab.clone(), MarkdownProjectContext::from_tab(st, self.tab_id, cx))
        };
        let Some(project) = project else {
            return div().size_full().flex().items_center().justify_center()
                .child(GlEmptyState::new("overview-select-project", "Select a project")
                    .description("Choose a project from Projects or Groups to view its overview and files.")
                    .illustration("empty-state/empty-projects-md").mode(GlEmptyStateMode::Full).render(cx))
                .into_any_element();
        };

        let header = render_project_header(&project, self.detail.as_ref(), self.starred, client.as_ref(), window, cx);
        let toolbar = render_repo_toolbar(self, &project, self.detail.as_ref(), cx);
        let commit_bar = render_commit_banner(self.latest_commit.as_ref(), self.commit_loading, self.commit_expanded, &self.state, cx);
        let show_commits = self.commits_loading || self.server_supports_commits;
        let table = render_file_table(
            &self.entries, &self.current_path, self.tree_loading, self.commits_loading, show_commits, cx,
        );
        let readme = self.readme_entry.as_ref().zip(self.readme_text.as_deref())
            .map(|(entry, text)| render_readme_card(entry, text, md_ctx, cx));
        let info = render_info_panel(
            &project, self.detail.as_ref(), &self.languages, &self.counts,
            &self.root_special, &self.current_ref, &self.state, cx,
        );

        div()
            .id("overview-scroll").size_full().overflow_y_scroll().px_6().py_4().child(
                div().w_full().flex().flex_col().child(header).child(
                    div().w_full().flex().flex_row().items_start().gap_6()
                        .child(
                            div().flex_1().min_w_0().flex().flex_col().gap_3()
                                .child(toolbar).child(commit_bar).child(table).children(readme),
                        )
                        .child(info),
                ),
            )
            .into_any_element()
    }
}
