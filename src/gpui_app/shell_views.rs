use gpui_kit::{
    component::ActiveTheme as _, div, AnyElement, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Styled as _, Window,
};

use crate::nav::Screen;

use super::{
    screens::{
        code_refs::{BranchesView, CommitsView, TagsView},
        groups::GroupsView,
        issues::IssuesView,
        manage::{ActivityView, LabelsView, MembersView},
        merge_requests::MergeRequestsView,
        ops::{
            releases::ReleasesView, runners::RunnersView, schedules::SchedulesView,
            search::SearchView,
        },
        overview::ProjectOverviewView,
        pipelines::PipelinesView,
        repository::RepositoryView,
    },
    shell::AppShell,
    shell_overlays::render_tab_restoring_placeholder,
};

macro_rules! shell_ensure_views {
    ($(($fn_name:ident, $pool_fn:ident, $ty:ty)),* $(,)?) => {
        $(
            pub fn $fn_name(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<$ty> {
                let tab_id = self.state.read(cx).active_tab_id;
                self.tab_views.$pool_fn(&self.state, tab_id, window, cx)
            }
        )*
    };
}

impl AppShell {
    shell_ensure_views!(
        (ensure_overview_view, ensure_overview, ProjectOverviewView),
        (ensure_activity_view, ensure_activity, ActivityView),
        (ensure_members_view, ensure_members, MembersView),
        (ensure_labels_view, ensure_labels, LabelsView),
        (ensure_repo_view, ensure_repo, RepositoryView),
        (ensure_pipelines_view, ensure_pipelines, PipelinesView),
        (ensure_mrs_view, ensure_mrs, MergeRequestsView),
        (ensure_branches_view, ensure_branches, BranchesView),
        (ensure_tags_view, ensure_tags, TagsView),
        (ensure_commits_view, ensure_commits, CommitsView),
        (ensure_issues_view, ensure_issues, IssuesView),
        (ensure_releases_view, ensure_releases, ReleasesView),
        (ensure_schedules_view, ensure_schedules, SchedulesView),
        (ensure_runners_view, ensure_runners, RunnersView),
        (ensure_search_view, ensure_search, SearchView),
        (ensure_groups_view, ensure_groups, GroupsView),
    );

    pub(super) fn render_screen_body(&self, cx: &Context<Self>) -> AnyElement {
        let (tab_id, screen, pending_restore) = {
            let st = self.state.read(cx);
            let t = st.active_tab();
            (t.id, t.screen, t.pending_restore.is_some())
        };
        match screen {
            Screen::Projects => return self.projects_view.clone().into_any_element(),
            Screen::Todos => return self.todos_view.clone().into_any_element(),
            Screen::Console => return self.console_view.clone().into_any_element(),
            Screen::Preferences => return self.preferences_view.clone().into_any_element(),
            _ => {}
        }
        if pending_restore && screen != Screen::Groups {
            return render_tab_restoring_placeholder(&self.state, cx);
        }
        self.tab_views.get(tab_id).and_then(|v| v.render_screen(screen)).unwrap_or_else(|| {
            div()
                .id("tab-loading-placeholder")
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Loading view…")
                .into_any_element()
        })
    }
}
