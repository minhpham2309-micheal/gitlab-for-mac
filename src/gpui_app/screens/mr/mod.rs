mod actions; mod activity; pub mod annotations; mod breadcrumb; mod cache;
mod changes; mod changes_chrome; mod comments; mod commits_tab; mod composer;
mod detail_header; mod detail_loader; mod discussion_card; mod edit_dialog;
mod events; mod list_ci; mod list_row; mod list_view; mod member_picker; mod merge_widget;
mod mutations; mod overview; mod pipelines_tab; mod realtime; mod realtime_apply; mod realtime_events; mod realtime_flush; mod sidebar;
mod test_summary_widget; mod widgets;

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use gpui_kit::{
    component::{
        diff::{DiffLinePosition, DiffMode, DiffState},
        input::{InputEvent, InputState, TextareaState},
    },
    div, px, AppContext as _, Context, Entity, IntoElement, ListAlignment, ListState,
    ParentElement as _, Render, Styled as _, Subscription, Task, Window,
};

use crate::gitlab::realtime::{RealtimeTopic, SubscriptionLease};
use crate::gitlab::{
    AwardEmoji, BridgeJob, Discussion, Job, MergeRequest, MergeabilityCheck, MrActivityFilter,
    MrApprovals, MrFilter, MrListCounts, MrPermissions, MrSortField, Pipeline, PipelineTestSummary,
    RawDiff, RepoCommit, SortDir, User,
};
use super::super::diff_hl::new_diff_state;
use super::super::markdown::MarkdownProjectContext;
use super::super::pajamas::components::{GlEmptyState, GlEmptyStateMode};
use super::super::state::{AppEvent, AppState, TabId};
use self::breadcrumb::render_mr_breadcrumb;
use self::cache::ActivityEntry;
use self::changes::render_mr_changes;
use self::commits_tab::render_mr_commits_tab;
use self::detail_header::render_mr_detail_header;
use self::list_view::render_mr_list_view;
use self::member_picker::MemberPickerKind;
use self::overview::render_mr_overview;
use self::pipelines_tab::render_mr_pipelines_tab;

pub struct MergeRequestsView {
    pub(crate) state: Entity<AppState>,
    pub(crate) tab_id: TabId,
    pub(crate) filter: MrFilter,
    pub(crate) sort_field: MrSortField,
    pub(crate) sort_dir: SortDir,
    pub(crate) page: usize,
    pub(crate) per_page: usize,
    pub(crate) next_page: Option<usize>,
    pub(crate) counts: MrListCounts,
    pub(crate) search_input: Entity<InputState>,
    pub(crate) search_history: Vec<String>,
    pub(crate) mrs: Vec<MergeRequest>,
    pub(crate) list_loading: bool,
    pub(crate) selected: Option<MergeRequest>,
    pub(crate) pending_iid: Option<u64>,
    pub(crate) active_tab: usize,
    pub(crate) approvals: Option<MrApprovals>,
    pub(crate) approvals_expanded: bool,
    pub(crate) merge_details_expanded: bool,
    pub(crate) mergeability_checks: Vec<MergeabilityCheck>,
    pub(crate) test_summary: Option<PipelineTestSummary>,
    pub(crate) test_summary_expanded: bool,
    pub(crate) edit_commit_msg: bool,
    pub(crate) commit_msg_input: Entity<TextareaState>,
    pub(crate) remove_source_branch: bool,
    pub(crate) squash_commits: bool,
    pub(crate) commits: Vec<RepoCommit>,
    pub(crate) mr_pipelines: Vec<Pipeline>,
    pub(crate) head_pipeline_jobs: Vec<Job>,
    pub(crate) head_pipeline_bridges: Vec<BridgeJob>,
    pub(crate) cached_stages: Vec<&'static str>,
    pub(crate) cached_activity: Vec<ActivityEntry>,
    pub(crate) overview_list: ListState,
    pub(crate) open_thread_cursor: usize,
    pub(crate) participants: Vec<User>,
    pub(crate) project_members: Vec<User>,
    pub(crate) members_loading: bool,
    pub(crate) members_loaded: bool,
    pub(crate) member_picker: Option<MemberPickerKind>,
    pub(crate) member_filter_input: Entity<InputState>,
    pub(crate) award_emojis: Vec<AwardEmoji>,
    pub(crate) todo_added: bool,
    pub(crate) activity_filter: MrActivityFilter,
    pub(crate) activity_desc: bool,
    pub(crate) raw_diffs: Vec<RawDiff>,
    pub(crate) fallback_notices: Vec<(String, String)>,
    pub(crate) has_truncated: bool,
    pub(crate) diff_state: Entity<DiffState>,
    pub(crate) diff_filter_input: Entity<InputState>,
    pub(crate) viewed_files: HashSet<String>,
    pub(crate) collapsed_diff_dirs: HashSet<String>,
    pub(crate) diff_tree_mode: bool,
    pub(crate) discussions: Vec<Discussion>,
    pub(crate) discussions_error: Option<String>,
    pub(crate) inline_target: Option<DiffLinePosition>,
    pub(crate) replying_to: Option<String>,
    pub(crate) comment_preview: bool,
    pub(crate) comment_input: Entity<TextareaState>,
    pub(crate) reply_input: Entity<InputState>,
    pub(crate) inline_input: Entity<InputState>,
    pub(crate) list_task: Option<Task<()>>,
    pub(crate) counts_task: Option<Task<()>>,
    pub(crate) pipelines_hydrate_task: Option<Task<()>>,
    pub(crate) detail_task: Option<Task<()>>,
    pub(crate) recheck_task: Option<Task<()>>,
    pub(crate) members_task: Option<Task<()>>,
    pub(crate) mutation_task: Option<Task<()>>,
    pub(crate) rt_leases: HashMap<RealtimeTopic, SubscriptionLease>,
    pub(crate) rt_task: Option<Task<()>>,
    pub(crate) rt_debounce_task: Option<Task<()>>,
    pub(crate) rt_dirty_flags: u8,
    pub(crate) rt_refresh_in_flight: bool,
    pub(crate) rt_last_resync: Option<Instant>,
    pub(crate) detail_refresh_gen: u64,
    pub(crate) diff_reload_pending: bool,
    pub(crate) pipeline_creating: bool,
    pub(crate) list_pipelines_hydrated: bool,
    pub(crate) list_dirty: bool,
    pub(crate) list_last_loaded_at: Option<Instant>,
    _subs: Vec<Subscription>,
}

impl MergeRequestsView {
    pub fn new(state: Entity<AppState>, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mode = if state.read(cx).prefs.default_diff_split { DiffMode::Split } else { DiffMode::Unified };
        let diff_state = cx.new(|cx| new_diff_state(Vec::new(), mode, cx));
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search or filter results..."));
        let comment_input = cx.new(|cx| TextareaState::new(window, cx).placeholder("Write a comment or drag your files here…"));
        let commit_msg_input = cx.new(|cx| TextareaState::new(window, cx).placeholder("Custom merge/squash commit message…"));
        let reply_input = cx.new(|cx| InputState::new(window, cx).placeholder("Reply…"));
        let inline_input = cx.new(|cx| InputState::new(window, cx).placeholder("Add inline review comment…"));
        let member_filter_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search users…"));
        let diff_filter_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search (e.g. *.rs)"));
        let sub_member = cx.subscribe_in(&member_filter_input, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) { cx.notify(); }
        });
        let sub_df = cx.subscribe_in(&diff_filter_input, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) { cx.notify(); }
        });
        let sub_search = cx.subscribe_in(&search_input, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) { this.submit_search(cx); }
        });
        let sub = cx.subscribe_in(&state, window, |this, _, ev: &AppEvent, _, cx| {
            this.handle_app_event(ev, cx);
        });
        cx.defer_in(window, |view, _, cx| view.bootstrap_on_mount(cx));
        Self {
            state, tab_id, filter: MrFilter::Open, sort_field: MrSortField::CreatedAt, sort_dir: SortDir::Desc,
            page: 1, per_page: 20, next_page: None, counts: MrListCounts::default(),
            search_input, search_history: Vec::new(), mrs: Vec::new(), list_loading: false,
            selected: None, pending_iid: None, active_tab: 0, approvals: None,
            approvals_expanded: false, merge_details_expanded: true, mergeability_checks: Vec::new(),
            test_summary: None, test_summary_expanded: false, edit_commit_msg: false, commit_msg_input,
            remove_source_branch: false, squash_commits: false, commits: Vec::new(),
            mr_pipelines: Vec::new(), head_pipeline_jobs: Vec::new(), head_pipeline_bridges: Vec::new(),
            cached_stages: Vec::new(), cached_activity: Vec::new(),
            overview_list: ListState::new(4, ListAlignment::Top, px(240.)), open_thread_cursor: 0,
            participants: Vec::new(), project_members: Vec::new(), members_loading: false,
            members_loaded: false, member_picker: None, member_filter_input, award_emojis: Vec::new(),
            todo_added: false, activity_filter: MrActivityFilter::All, activity_desc: false,
            raw_diffs: Vec::new(), fallback_notices: Vec::new(), has_truncated: false, diff_state,
            diff_filter_input, viewed_files: HashSet::new(), collapsed_diff_dirs: HashSet::new(), diff_tree_mode: true,
            discussions: Vec::new(), discussions_error: None, inline_target: None,
            replying_to: None, comment_preview: false, comment_input, reply_input, inline_input,
            list_task: None, counts_task: None, pipelines_hydrate_task: None, detail_task: None,
            recheck_task: None, members_task: None, mutation_task: None,
            rt_leases: HashMap::new(), rt_task: None, rt_debounce_task: None,
            rt_dirty_flags: 0, rt_refresh_in_flight: false, rt_last_resync: None,
            detail_refresh_gen: 0, diff_reload_pending: false, pipeline_creating: false, list_pipelines_hydrated: false,
            list_dirty: false, list_last_loaded_at: None,
            _subs: vec![sub_search, sub_member, sub_df, sub],
        }
    }

    pub fn diff_mode(&self, cx: &gpui_kit::App) -> DiffMode { self.diff_state.read(cx).mode() }
    pub fn selected_iid(&self) -> Option<u64> { self.selected.as_ref().map(|m| m.iid) }
    pub fn selected_mr(&self) -> Option<&MergeRequest> { self.selected.as_ref() }
    pub fn active_tab(&self) -> usize { self.active_tab }
    pub fn filter(&self) -> MrFilter { self.filter }
    pub fn viewed_file_count(&self) -> usize { self.viewed_files.len() }
    pub fn diff_reload_pending(&self) -> bool { self.diff_reload_pending }
    pub fn is_pipeline_creating(&self) -> bool { self.pipeline_creating }
    pub fn remove_source_branch(&self) -> bool { self.remove_source_branch }
    pub fn squash_commits(&self) -> bool { self.squash_commits }
    pub fn discussions(&self) -> &[Discussion] { &self.discussions }
    pub fn raw_diffs(&self) -> &[RawDiff] { &self.raw_diffs }
    pub fn draft_texts(&self, cx: &gpui_kit::App) -> (String, String, String) {
        (
            self.comment_input.read(cx).value().to_string(),
            self.reply_input.read(cx).value().to_string(),
            self.inline_input.read(cx).value().to_string(),
        )
    }

    pub(crate) fn mr_permissions(&self, mr: &MergeRequest, cx: &gpui_kit::App) -> MrPermissions {
        let st = self.state.read(cx);
        let me = st.current_user.as_ref().map(|u| u.id);
        let perms = st.tab(self.tab_id).map(|t| t.project_permissions).unwrap_or_default();
        perms.mr_permissions(mr, self.approvals.as_ref(), me)
    }

    pub fn toggle_diff_mode(&mut self, cx: &mut Context<Self>) {
        let next = if self.diff_state.read(cx).mode() == DiffMode::Split { DiffMode::Unified } else { DiffMode::Split };
        self.diff_state.update(cx, |ds, cx| ds.set_mode(next, cx));
        cx.notify();
    }
}

impl Render for MergeRequestsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (project, client, md_ctx) = {
            let st = self.state.read(cx);
            let proj = st.tab(self.tab_id).and_then(|t| t.project.clone());
            (proj, st.gitlab.clone(), MarkdownProjectContext::from_tab(st, self.tab_id, cx))
        };
        let Some(project) = project else {
            return div().size_full().flex().items_center().justify_center()
                .child(GlEmptyState::new("mr-select-project", "Select a project")
                    .description("Choose a project to view and review its merge requests.")
                    .illustration("empty-state/empty-merge-requests-md").mode(GlEmptyStateMode::Full).render(cx))
                .into_any_element();
        };
        let breadcrumb = render_mr_breadcrumb(&project, self.selected.as_ref().map(|m| m.iid), &self.state, window, cx);
        let body = if let Some(mr) = self.selected.clone() {
            let header = render_mr_detail_header(self, &mr, cx);
            let tab_body = match self.active_tab {
                0 => render_mr_overview(self, &mr, &project, md_ctx, client.as_ref(), cx).into_any_element(),
                1 => render_mr_commits_tab(self, &mr, cx).into_any_element(),
                2 => render_mr_pipelines_tab(self, &mr, cx).into_any_element(),
                _ => render_mr_changes(self, &mr, md_ctx, cx).into_any_element(),
            };
            div().flex_1().min_h_0().flex().flex_col().child(header)
                .child(div().flex_1().min_h_0().flex().flex_col().child(tab_body)).into_any_element()
        } else {
            render_mr_list_view(self, &project, client.as_ref(), cx).into_any_element()
        };
        div().size_full().flex().flex_col().child(breadcrumb).child(body).into_any_element()
    }
}
