use std::time::Instant;

use gpui_kit::{
    component::input::{InputEvent, InputState}, div, px, AppContext as _, Context, Entity,
    InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, TestSupportExt as _, Window,
};

use crate::gitlab::{
    AccessRequest, MemberSortField, MemberTab, ProjectMember, SharedGroup, SortDir,
};
use crate::nav::Screen;

use super::super::super::pajamas::{
    components::{
        GlAlert, GlAlertVariant, GlEmptyState, GlEmptyStateMode, GlPagination, GlTab, GlTabs,
    },
    foundations::{FontWeightToken, SpacingScale, TypeScale},
    loading::GlSkeletonLoader,
    search::GlFilteredSearchState,
    tokens::ActivePajamasTokens as _,
};
use super::super::super::state::{AppEvent, AppState, TabId};
use super::members_cells::{render_members_header_actions, render_members_toolbar};
use super::members_editor::ActiveMemberEditor;
use super::members_invite_modal::InviteModalState;
use super::members_model::{
    filter_and_sort_members, member_filter_specs, paginate_slice, MEMBERS_PER_PAGE,
};
use super::members_subtables::{render_access_requests_subtable, render_groups_subtable};
use super::members_table::render_members_table;

pub struct MembersView {
    pub(super) state: Entity<AppState>,
    pub(super) tab_id: TabId,
    pub(super) active_tab: MemberTab,
    pub(super) filter_state: Entity<GlFilteredSearchState>,
    pub(super) filter_input: Entity<InputState>,
    pub(super) sort_field: MemberSortField,
    pub(super) sort_dir: SortDir,
    pub(super) sort_menu_open: bool,
    pub(super) open_row_menu: Option<u64>,
    pub(super) active_editor: Option<ActiveMemberEditor>,
    pub(super) invite_modal: Option<InviteModalState>,
    pub(super) invite_modal_gen: u64,
    pub(super) page: usize,
    pub(super) members: Vec<ProjectMember>,
    pub(super) shared_groups: Vec<SharedGroup>,
    pub(super) access_requests: Vec<AccessRequest>,
    pub(super) degraded_to_rest: bool,
    pub(super) loading: bool,
    pub(super) error: Option<String>,
    pub(super) req_seq: u64,
    pub(super) last_loaded_at: Option<Instant>,
    pub(super) dirty: bool,
    pub(super) load_task: Option<Task<()>>,
    pub(super) access_req_task: Option<Task<()>>,
    pub(super) mutation_task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl MembersView {
    pub fn new(state: Entity<AppState>, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter_state = cx.new(|_| GlFilteredSearchState::new(member_filter_specs()));
        let filter_input = cx.new(|cx| InputState::new(window, cx).placeholder("Filter members"));
        let sub_in = cx.subscribe_in(&filter_input, window, |this, inp, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                let draft = inp.read(cx).value().to_string();
                this.filter_state.update(cx, |fs, _| { fs.draft = draft; fs.suggestions_open = !fs.active_suggestions().is_empty(); });
                this.page = 1;
                this.clear_active_editor();
                cx.notify();
            }
        });
        let sub_fs = cx.observe(&filter_state, |this, _, cx| { this.page = 1; this.clear_active_editor(); cx.notify(); });
        let sub_st = cx.subscribe_in(&state, window, |this, _, ev: &AppEvent, w, cx| this.handle_app_event(ev, w, cx));
        cx.defer_in(window, |view, _, cx| {
            if view.state.read(cx).is_tab_screen_active(view.tab_id, Screen::Members) { view.sync_web_url(cx); view.load_all(false, cx); }
        });
        Self {
            state, tab_id, active_tab: MemberTab::Members, filter_state, filter_input,
            sort_field: MemberSortField::Account, sort_dir: SortDir::Asc, sort_menu_open: false,
            open_row_menu: None, active_editor: None, invite_modal: None, invite_modal_gen: 0,
            page: 1, members: Vec::new(), shared_groups: Vec::new(), access_requests: Vec::new(),
            degraded_to_rest: false, loading: false, error: None, req_seq: 0, last_loaded_at: None,
            dirty: false, load_task: None, access_req_task: None, mutation_task: None,
            _subs: vec![sub_in, sub_fs, sub_st],
        }
    }

    pub fn member_count(&self) -> usize { self.members.len() }
    pub fn active_tab(&self) -> MemberTab { self.active_tab }
    pub fn filter_state(&self) -> &Entity<GlFilteredSearchState> { &self.filter_state }
    pub fn filter_input(&self) -> &Entity<InputState> { &self.filter_input }
    pub fn has_active_editor(&self) -> bool { self.active_editor.is_some() }
    pub fn is_editor_saving(&self) -> bool { self.active_editor.as_ref().is_some_and(|e| e.saving) }

    pub fn set_fixture_data(
        &mut self, members: Vec<ProjectMember>, groups: Vec<SharedGroup>, reqs: Vec<AccessRequest>,
        cx: &mut Context<Self>,
    ) {
        (self.members, self.shared_groups, self.access_requests, self.loading, self.error) =
            (members, groups, reqs, false, None);
        cx.notify();
    }

    pub fn filtered_members(&self, cx: &gpui_kit::App) -> Vec<ProjectMember> {
        filter_and_sort_members(&self.members, self.active_tab, self.filter_state.read(cx), self.sort_field, self.sort_dir)
    }

    fn visible_tabs(&self, can_manage: bool) -> Vec<(MemberTab, GlTab)> {
        let direct_n = self.members.iter().filter(|m| m.is_direct).count();
        let mut out = vec![
            (MemberTab::Members, GlTab::new("members", "Members").badge(self.members.len().to_string())),
            (MemberTab::Direct, GlTab::new("direct", "Direct members").badge(direct_n.to_string())),
        ];
        if !self.shared_groups.is_empty() || can_manage {
            out.push((MemberTab::Groups, GlTab::new("groups", "Groups").badge(self.shared_groups.len().to_string())));
        }
        if can_manage && (!self.access_requests.is_empty() || self.loading) {
            out.push((MemberTab::AccessRequests, GlTab::new("requests", "Access requests").badge(self.access_requests.len().to_string())));
        }
        out
    }
}

impl Render for MembersView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (project, client, perms, me_id) = {
            let st = self.state.read(cx);
            let tab = st.tab(self.tab_id);
            (tab.and_then(|t| t.project.clone()), st.gitlab.clone(), tab.map(|t| t.project_permissions).unwrap_or_default(), st.current_user.as_ref().map(|u| u.id))
        };
        let Some(project) = project else {
            return div().id("manage-members-empty-proj").size_full().flex().items_center().justify_center()
                .child(GlEmptyState::new("mem-no-proj", "Select a project").description("Choose a project to view its members.")
                    .illustration("empty-state/empty-friends-md").mode(GlEmptyStateMode::Full).render(cx)).into_any_element();
        };
        let (t, can_manage) = (cx.pajamas(), perms.can_manage_members());
        let actions = render_members_header_actions(self, &project.web_url, client.as_ref(), can_manage, cx);
        let vis_tabs = self.visible_tabs(can_manage);
        let active_ix = vis_tabs.iter().position(|(k, _)| *k == self.active_tab).unwrap_or(0);
        let effective_tab = vis_tabs.get(active_ix).map(|(k, _)| *k).unwrap_or(MemberTab::Members);
        let tab_keys: Vec<MemberTab> = vis_tabs.iter().map(|(k, _)| *k).collect();
        let ent_tab = cx.entity().clone();
        let tabs_bar = GlTabs::new("mem-tabs", vis_tabs.into_iter().map(|(_, gt)| gt).collect(), active_ix)
            .on_select(move |ix, _, _, cx| if let Some(&k) = tab_keys.get(ix) {
                ent_tab.update(cx, |v, cx| { v.active_tab = k; v.page = 1; v.clear_active_editor(); cx.notify(); });
            }).render(window, cx);
        let toolbar = matches!(effective_tab, MemberTab::Members | MemberTab::Direct).then(|| render_members_toolbar(self, window, cx));
        let body = if self.loading && self.members.is_empty() {
            div().p(px(SpacingScale::S5)).child(GlSkeletonLoader::new("mem-skel").lines(6).render(cx)).into_any_element()
        } else if let Some(err) = self.error.clone() {
            let ent_retry = cx.entity().clone();
            GlAlert::new("mem-err", err).title("Failed to load members").variant(GlAlertVariant::Danger).dismissible(false)
                .primary_action("Retry", move |_, _, cx| ent_retry.update(cx, |v, cx| v.load_all(true, cx))).render(window, cx)
        } else {
            match effective_tab {
                MemberTab::Groups => render_groups_subtable(self, &self.shared_groups, can_manage, cx),
                MemberTab::AccessRequests => render_access_requests_subtable(&self.access_requests, client.as_ref(), can_manage, cx),
                MemberTab::Members | MemberTab::Direct => {
                    let filtered = filter_and_sort_members(&self.members, effective_tab, self.filter_state.read(cx), self.sort_field, self.sort_dir);
                    if filtered.is_empty() {
                        let has_q = !self.filter_state.read(cx).serialize_query().is_empty();
                        GlEmptyState::new("mem-empty", if has_q { "No matching members" } else { "No members found" })
                            .description(if has_q { "Try adjusting or clearing your filter criteria." } else { "Project members will appear here." })
                            .illustration(if has_q { "empty-state/empty-search-md" } else { "empty-state/empty-friends-md" })
                            .mode(GlEmptyStateMode::Full).render(cx)
                    } else {
                        let (slice, cur_p, total_p) = paginate_slice(&filtered, self.page, MEMBERS_PER_PAGE);
                        let table = render_members_table(self, &slice, client.as_ref(), me_id, perms, window, cx);
                        let ent_pg = cx.entity().clone();
                        div().flex().flex_col().gap(px(SpacingScale::S3)).child(table)
                            .children((total_p > 1).then(|| div().w_full().py(px(SpacingScale::S2)).flex().justify_center().child(
                                GlPagination::new("mem-pager", cur_p, total_p)
                                    .on_change(move |p, _, cx| ent_pg.update(cx, |v, cx| { v.page = p; v.clear_active_editor(); cx.notify(); })).render(cx)
                            ))).into_any_element()
                    }
                }
            }
        };
        let subtitle = if can_manage {
            format!("You can invite a new member to {} or invite another group.", project.name)
        } else {
            "Members can be added by project Maintainers or Owners.".into()
        };
        let degraded = self.degraded_to_rest.then(|| GlAlert::new("mem-rest-fb", "Some source/activity metadata unavailable on this GitLab server").variant(GlAlertVariant::Info).dismissible(false).render(window, cx));
        div().id("manage-members-screen").size_full().flex().flex_col().items_center().px_6().pt_4().overflow_hidden()
            .child(div().w_full().max_w(px(1200.0)).flex_1().min_h_0().flex().flex_col()
                .child(div().w_full().pb(px(SpacingScale::S4)).flex().items_start().justify_between().gap_4()
                    .child(div().flex().flex_col().gap(px(4.0)).min_w_0()
                        .child(div().text_size(TypeScale::S700.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child("Project members"))
                        .child(div().text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).child(subtitle)))
                    .child(actions))
                .child(tabs_bar).children(toolbar)
                .children(degraded.map(|b| div().pt(px(SpacingScale::S3)).child(b)))
                .child(div().id("mem-scroll").flex_1().min_h_0().overflow_y_scroll().pb_6().child(body)))
            .test_support().into_any_element()
    }
}
