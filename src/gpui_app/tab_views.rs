use std::collections::HashMap;

use gpui_kit::{AnyElement, App, AppContext as _, Entity, IntoElement, Window};

use crate::nav::Screen;

use super::screens::{
    code_refs::{BranchesView, CommitsView, TagsView},
    groups::GroupsView,
    issues::IssuesView,
    manage::{ActivityView, LabelsView, MembersView},
    merge_requests::MergeRequestsView,
    ops::{releases::ReleasesView, runners::RunnersView, schedules::SchedulesView, search::SearchView},
    overview::ProjectOverviewView,
    pipelines::PipelinesView,
    repository::RepositoryView,
};
use super::state::{AppState, ScreenCommand, TabId};
use super::tabs::replay_command_for_target;

pub const MAX_LIVE_TAB_VIEWS: usize = 8;

#[derive(Default)]
pub struct TabViews {
    pub(crate) overview: Option<Entity<ProjectOverviewView>>,
    pub(crate) activity: Option<Entity<ActivityView>>,
    pub(crate) members: Option<Entity<MembersView>>,
    pub(crate) labels: Option<Entity<LabelsView>>,
    pub(crate) repo: Option<Entity<RepositoryView>>,
    pub(crate) pipelines: Option<Entity<PipelinesView>>,
    pub(crate) mrs: Option<Entity<MergeRequestsView>>,
    pub(crate) branches: Option<Entity<BranchesView>>,
    pub(crate) tags: Option<Entity<TagsView>>,
    pub(crate) commits: Option<Entity<CommitsView>>,
    pub(crate) issues: Option<Entity<IssuesView>>,
    pub(crate) releases: Option<Entity<ReleasesView>>,
    pub(crate) schedules: Option<Entity<SchedulesView>>,
    pub(crate) runners: Option<Entity<RunnersView>>,
    pub(crate) search: Option<Entity<SearchView>>,
    pub(crate) groups: Option<Entity<GroupsView>>,
}

impl TabViews {
    pub fn has_unsent_draft(&self, cx: &App) -> bool {
        self.mrs.as_ref().is_some_and(|v| v.read(cx).has_unsent_draft(cx))
            || self.issues.as_ref().is_some_and(|v| v.read(cx).has_unsent_draft(cx))
            || self.tags.as_ref().is_some_and(|v| v.read(cx).has_unsent_draft(cx))
            || self.labels.as_ref().is_some_and(|v| v.read(cx).has_unsent_draft(cx))
    }

    pub fn render_screen(&self, screen: Screen) -> Option<AnyElement> {
        match screen {
            Screen::ProjectOverview => self.overview.clone().map(IntoElement::into_any_element),
            Screen::Activity => self.activity.clone().map(IntoElement::into_any_element),
            Screen::Members => self.members.clone().map(IntoElement::into_any_element),
            Screen::Labels => self.labels.clone().map(IntoElement::into_any_element),
            Screen::Repository => self.repo.clone().map(IntoElement::into_any_element),
            Screen::Pipelines => self.pipelines.clone().map(IntoElement::into_any_element),
            Screen::MergeRequests => self.mrs.clone().map(IntoElement::into_any_element),
            Screen::Branches => self.branches.clone().map(IntoElement::into_any_element),
            Screen::Tags => self.tags.clone().map(IntoElement::into_any_element),
            Screen::Commits => self.commits.clone().map(IntoElement::into_any_element),
            Screen::Issues => self.issues.clone().map(IntoElement::into_any_element),
            Screen::Releases => self.releases.clone().map(IntoElement::into_any_element),
            Screen::Schedules => self.schedules.clone().map(IntoElement::into_any_element),
            Screen::Runners => self.runners.clone().map(IntoElement::into_any_element),
            Screen::Search => self.search.clone().map(IntoElement::into_any_element),
            Screen::Groups => self.groups.clone().map(IntoElement::into_any_element),
            Screen::Projects | Screen::Todos | Screen::Console | Screen::Preferences => None,
        }
    }

    fn ensure_screen(&mut self, screen: Screen, state: &Entity<AppState>, id: TabId, w: &mut Window, cx: &mut App) {
        match screen {
            Screen::ProjectOverview => { self.overview.get_or_insert_with(|| cx.new(|cx| ProjectOverviewView::new(state.clone(), id, w, cx))); }
            Screen::Activity => { self.activity.get_or_insert_with(|| cx.new(|cx| ActivityView::new(state.clone(), id, w, cx))); }
            Screen::Members => { self.members.get_or_insert_with(|| cx.new(|cx| MembersView::new(state.clone(), id, w, cx))); }
            Screen::Labels => { self.labels.get_or_insert_with(|| cx.new(|cx| LabelsView::new(state.clone(), id, w, cx))); }
            Screen::Repository => { self.repo.get_or_insert_with(|| cx.new(|cx| RepositoryView::new(state.clone(), id, w, cx))); }
            Screen::Pipelines => { self.pipelines.get_or_insert_with(|| cx.new(|cx| PipelinesView::new(state.clone(), id, w, cx))); }
            Screen::MergeRequests => { self.mrs.get_or_insert_with(|| cx.new(|cx| MergeRequestsView::new(state.clone(), id, w, cx))); }
            Screen::Branches => { self.branches.get_or_insert_with(|| cx.new(|cx| BranchesView::new(state.clone(), id, w, cx))); }
            Screen::Tags => { self.tags.get_or_insert_with(|| cx.new(|cx| TagsView::new(state.clone(), id, w, cx))); }
            Screen::Commits => { self.commits.get_or_insert_with(|| cx.new(|cx| CommitsView::new(state.clone(), id, w, cx))); }
            Screen::Issues => { self.issues.get_or_insert_with(|| cx.new(|cx| IssuesView::new(state.clone(), id, w, cx))); }
            Screen::Releases => { self.releases.get_or_insert_with(|| cx.new(|cx| ReleasesView::new(state.clone(), id, w, cx))); }
            Screen::Schedules => { self.schedules.get_or_insert_with(|| cx.new(|cx| SchedulesView::new(state.clone(), id, w, cx))); }
            Screen::Runners => { self.runners.get_or_insert_with(|| cx.new(|cx| RunnersView::new(state.clone(), id, w, cx))); }
            Screen::Search => { self.search.get_or_insert_with(|| cx.new(|cx| SearchView::new(state.clone(), id, w, cx))); }
            Screen::Groups => { self.groups.get_or_insert_with(|| cx.new(|cx| GroupsView::new(state.clone(), id, w, cx))); }
            Screen::Projects | Screen::Todos | Screen::Console | Screen::Preferences => {}
        }
    }
}

#[derive(Default)]
pub struct RenderEnsureResult {
    pub replay: Option<(TabId, ScreenCommand)>,
    pub evicted: Vec<TabId>,
}

#[derive(Default)]
pub struct TabViewPool {
    entries: HashMap<TabId, TabViews>,
}

macro_rules! ensure_view_fns {
    ($(($fn_name:ident, $field:ident, $ty:ty)),* $(,)?) => {
        $(
            pub fn $fn_name(&mut self, state: &Entity<AppState>, tab_id: TabId, w: &mut Window, cx: &mut App) -> Entity<$ty> {
                let ent = self.entries.entry(tab_id).or_default().$field
                    .get_or_insert_with(|| cx.new(|cx| <$ty>::new(state.clone(), tab_id, w, cx))).clone();
                let evicted = self.evict_overflow_entries(state, tab_id, cx);
                Self::clear_evicted_summaries(state, &evicted, cx);
                ent
            }
        )*
    };
}

impl TabViewPool {
    pub fn clear(&mut self) { self.entries.clear(); }
    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
    pub fn contains(&self, id: TabId) -> bool { self.entries.contains_key(&id) }
    pub fn get(&self, id: TabId) -> Option<&TabViews> { self.entries.get(&id) }
    pub fn is_per_tab_screen(screen: Screen) -> bool {
        !matches!(screen, Screen::Projects | Screen::Todos | Screen::Console | Screen::Preferences)
    }

    pub fn reconcile_and_ensure(&mut self, state: &Entity<AppState>, window: &mut Window, cx: &mut App) {
        let res = self.ensure_active_inner(state, window, cx, true);
        Self::clear_evicted_summaries(state, &res.evicted, cx);
    }

    /// Ensures the active tab's view exists without mutating `AppState` (safe inside `Render::render`).
    pub fn ensure_active_for_render(&mut self, state: &Entity<AppState>, window: &mut Window, cx: &mut App) -> RenderEnsureResult {
        self.ensure_active_inner(state, window, cx, false)
    }

    fn ensure_active_inner(&mut self, state: &Entity<AppState>, w: &mut Window, cx: &mut App, stage_now: bool) -> RenderEnsureResult {
        if !state.read(cx).is_authenticated() {
            if state.read(cx).active_host.is_none() {
                self.entries.clear();
            }
            return RenderEnsureResult::default();
        }
        let live_ids: Vec<TabId> = state.read(cx).tabs.iter().map(|t| t.id).collect();
        self.entries.retain(|id, _| live_ids.contains(id));
        let (active_id, screen, pending_restore, project_id, target, has_pending_cmd) = {
            let st = state.read(cx);
            let t = st.active_tab();
            (t.id, t.screen, t.pending_restore.is_some(), t.project.as_ref().map(|p| p.id), t.history.current().target.clone(), t.pending_screen_cmd.is_some())
        };
        if !Self::is_per_tab_screen(screen) || (pending_restore && screen != Screen::Groups) {
            return RenderEnsureResult { replay: None, evicted: self.evict_overflow_entries(state, active_id, cx) };
        }
        let had_entry = self.entries.contains_key(&active_id);
        let mut replay = None;
        if !had_entry && !has_pending_cmd {
            let cmd = project_id.map(|pid| replay_command_for_target(pid, screen, &target))
                .or_else(|| (screen == Screen::Groups).then(|| replay_command_for_target(0, screen, &target)))
                .flatten();
            if let Some(cmd) = cmd {
                if stage_now { state.update(cx, |s, _| s.stage_pending_command(active_id, cmd)); }
                else { replay = Some((active_id, cmd)); }
            }
        }
        self.entries.entry(active_id).or_default().ensure_screen(screen, state, active_id, w, cx);
        RenderEnsureResult { replay, evicted: self.evict_overflow_entries(state, active_id, cx) }
    }

    fn evict_overflow_entries(&mut self, state: &Entity<AppState>, protected_id: TabId, cx: &App) -> Vec<TabId> {
        let mut evicted = Vec::new();
        while self.entries.len() > MAX_LIVE_TAB_VIEWS {
            let candidates: Vec<(TabId, u64, bool)> = {
                let st = state.read(cx);
                self.entries.iter().filter(|(id, _)| **id != protected_id)
                    .map(|(&id, v)| (id, st.tab(id).map(|t| t.last_accessed_seq).unwrap_or(0), v.has_unsent_draft(cx)))
                    .collect()
            };
            let victim = candidates.iter().filter(|(_, _, d)| !d).min_by_key(|(_, s, _)| *s)
                .or_else(|| candidates.iter().min_by_key(|(_, s, _)| *s)).map(|(id, _, _)| *id);
            let Some(id) = victim else { break };
            self.entries.remove(&id);
            evicted.push(id);
        }
        evicted
    }

    fn clear_evicted_summaries(state: &Entity<AppState>, evicted: &[TabId], cx: &mut App) {
        if !evicted.is_empty() {
            state.update(cx, |s, _| { for &id in evicted { s.clear_tab_summary_on_evict(id); } });
        }
    }

    ensure_view_fns!(
        (ensure_overview, overview, ProjectOverviewView),
        (ensure_activity, activity, ActivityView),
        (ensure_members, members, MembersView),
        (ensure_labels, labels, LabelsView),
        (ensure_repo, repo, RepositoryView),
        (ensure_pipelines, pipelines, PipelinesView),
        (ensure_mrs, mrs, MergeRequestsView),
        (ensure_branches, branches, BranchesView),
        (ensure_tags, tags, TagsView),
        (ensure_commits, commits, CommitsView),
        (ensure_issues, issues, IssuesView),
        (ensure_releases, releases, ReleasesView),
        (ensure_schedules, schedules, SchedulesView),
        (ensure_runners, runners, RunnersView),
        (ensure_search, search, SearchView),
        (ensure_groups, groups, GroupsView),
    );
}
