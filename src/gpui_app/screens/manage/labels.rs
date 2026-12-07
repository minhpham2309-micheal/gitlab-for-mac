use std::time::Instant;

use gpui_kit::{
    base::Align, component::input::InputState, div, px, App, AppContext as _, Context, Entity,
    InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, TestSupportExt as _, Window,
};

use crate::gitlab::{LabelSortField, LabelTab, ProjectLabel, SortDir};
use crate::nav::Screen;

use super::super::super::pajamas::{
    animated_icons::{AnimatedIconProps, GlAnimatedSortIcon},
    components::{
        GlAlert, GlAlertVariant, GlButton, GlButtonCategory, GlButtonGroup, GlButtonSize,
        GlButtonVariant, GlEmptyState, GlEmptyStateMode, GlTab, GlTabs,
    },
    dropdowns::{
        GlDisclosureDropdown, GlDisclosureDropdownGroup, GlDisclosureDropdownItem, GlDropdownWidth,
    },
    foundations::{FontWeightToken, SpacingScale, TypeScale},
    loading::GlSkeletonLoader,
    search::GlSearchBoxByClick,
    tokens::ActivePajamasTokens as _,
};
use super::super::super::state::{AppEvent, AppState, TabId};
use super::labels_form::{render_label_form, LabelFormState};
use super::labels_model::{filter_and_sort_labels, labels_web_url};
use super::labels_row::render_labels_sections;
use super::open_gitlab_url_with_feedback;

pub struct LabelsView {
    pub(super) state: Entity<AppState>,
    pub(super) tab_id: TabId,
    pub(super) active_tab: LabelTab,
    pub(super) search_input: Entity<InputState>,
    pub(super) query: String,
    pub(super) sort_field: LabelSortField,
    pub(super) sort_dir: SortDir,
    pub(super) sort_menu_open: bool,
    pub(super) open_row_menu: Option<u64>,
    pub(super) form: Option<LabelFormState>,
    pub(super) labels: Vec<ProjectLabel>,
    pub(super) loading: bool,
    pub(super) error: Option<String>,
    pub(super) req_seq: u64,
    pub(super) last_loaded_at: Option<Instant>,
    pub(super) dirty: bool,
    pub(super) load_task: Option<Task<()>>,
    pub(super) mutation_task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl LabelsView {
    pub fn new(state: Entity<AppState>, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search labels"));
        let sub = cx.subscribe_in(&state, window, |this, _, ev: &AppEvent, w, cx| this.handle_app_event(ev, w, cx));
        cx.defer_in(window, |view, w, cx| {
            if !view.state.read(cx).is_tab_screen_active(view.tab_id, Screen::Labels) { return; }
            view.sync_web_url(cx);
            if let Some(cmd) = view.state.update(cx, |s, _| s.take_pending_command(view.tab_id, Screen::Labels)) {
                view.apply_command(cmd, w, cx);
            }
            view.load_labels(cx);
        });
        Self {
            state, tab_id, active_tab: LabelTab::Active, search_input, query: String::new(),
            sort_field: LabelSortField::Name, sort_dir: SortDir::Asc, sort_menu_open: false,
            open_row_menu: None, form: None, labels: Vec::new(), loading: false, error: None,
            req_seq: 0, last_loaded_at: None, dirty: false, load_task: None, mutation_task: None,
            _subs: vec![sub],
        }
    }

    pub fn has_unsent_draft(&self, cx: &App) -> bool { self.form.as_ref().is_some_and(|f| f.is_dirty(cx)) }
    pub fn active_tab(&self) -> LabelTab { self.active_tab }
    pub fn label_count(&self) -> usize { self.labels.len() }
    pub fn is_form_open(&self) -> bool { self.form.is_some() }

    pub fn set_fixture_labels(&mut self, labels: Vec<ProjectLabel>, cx: &mut Context<Self>) {
        (self.labels, self.loading, self.error) = (labels, false, None);
        cx.notify();
    }

    pub fn set_fixture_form_title(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = &self.form {
            f.title_input.update(cx, |i, cx| i.set_value(title.to_string(), window, cx));
            cx.notify();
        }
    }

    pub fn set_fixture_tab(&mut self, tab: LabelTab, cx: &mut Context<Self>) {
        self.active_tab = tab;
        cx.notify();
    }
}

impl Render for LabelsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (project, client, perms) = {
            let st = self.state.read(cx);
            let tab = st.tab(self.tab_id);
            (tab.and_then(|t| t.project.clone()), st.gitlab.clone(), tab.map(|t| t.project_permissions).unwrap_or_default())
        };
        let Some(project) = project else {
            return div().id("manage-labels-empty-proj").size_full().flex().items_center().justify_center()
                .child(GlEmptyState::new("lbl-no-proj", "Select a project").description("Choose a project to manage its labels.")
                    .illustration("empty-state/empty-labels-md").mode(GlEmptyStateMode::Full).render(cx)).into_any_element();
        };
        if let Some(form) = &self.form {
            return div().id("manage-labels-form-screen").size_full().flex().flex_col().items_center().px_6().pt_5().overflow_y_scroll()
                .child(render_label_form(form, window, cx)).test_support().into_any_element();
        }
        let (t, can_manage) = (cx.pajamas(), perms.can_manage_labels());
        let mut actions = div().flex().items_center().gap(px(SpacingScale::S2));
        if can_manage {
            let ent_new = cx.entity().clone();
            actions = actions.child(GlButton::new("lbl-new").label("New label").variant(GlButtonVariant::Confirm).size(GlButtonSize::Small)
                .on_click(move |_, w, cx| ent_new.update(cx, |v, cx| v.open_new_label_form(w, cx))).render(cx));
        }
        let ent_ref = cx.entity().clone();
        actions = actions.child(GlButton::new("lbl-refresh").icon("retry").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
            .loading(self.loading).on_click(move |_, _, cx| ent_ref.update(cx, |v, cx| v.load_labels(cx))).render(cx));
        if let (Some(web), Some(gl)) = (labels_web_url(&project.web_url), client.as_ref()) {
            let (origin, token, st_web) = (gl.origin().clone(), gl.auth().token.clone(), self.state.clone());
            actions = actions.child(GlButton::new("lbl-open-web").icon("external-link").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                .on_click(move |_, w, cx| open_gitlab_url_with_feedback(&web, &origin, &token, &st_web, w, cx)).render(cx));
        }
        let ent_tab = cx.entity().clone();
        let tabs_bar = GlTabs::new("lbl-tabs", LabelTab::ALL.iter().map(|lt| GlTab::new(lt.id(), lt.label())).collect(), self.active_tab.index())
            .on_select(move |ix, _, _, cx| if let Some(&lt) = LabelTab::ALL.get(ix) {
                ent_tab.update(cx, |v, cx| {
                    let reload = (v.active_tab == LabelTab::Archived) != (lt == LabelTab::Archived);
                    v.active_tab = lt;
                    if reload { v.labels.clear(); v.load_labels(cx); } else { cx.notify(); }
                });
            }).render(window, cx);
        let (ent_q, ent_s, ent_so, ent_dir) = (cx.entity().clone(), cx.entity().clone(), cx.entity().clone(), cx.entity().clone());
        let search = GlSearchBoxByClick::new("lbl-search", self.search_input.clone())
            .on_submit(move |q, _, cx| { let qs = q.to_string(); ent_q.update(cx, |v, cx| { v.query = qs; cx.notify(); }); }).render(window, cx);
        let sort_items = LabelSortField::ALL.iter().map(|&f| {
            let e = ent_s.clone();
            GlDisclosureDropdownItem::action(f.label(), f.label(), move |_, _, cx| e.update(cx, |v, cx| { v.sort_field = f; cx.notify(); }))
        }).collect();
        let sort_dd = GlDisclosureDropdown::new("lbl-sort-dd", self.sort_menu_open, self.sort_field.label()).width(GlDropdownWidth::Sm).align(Align::End)
            .group(GlDisclosureDropdownGroup::new(sort_items)).on_open_change(move |o, _, cx| ent_so.update(cx, |v, cx| { v.sort_menu_open = o; cx.notify(); })).render(window, cx);
        let dir_btn = div().id("lbl-sort-dir").h(px(32.0)).px(px(SpacingScale::S3)).flex().items_center().justify_center()
            .border_l_1().border_color(t.border_default.hsla()).bg(t.bg_default.hsla()).cursor_pointer().hover(|s| s.bg(t.bg_subtle.hsla()))
            .on_click(move |_, _, cx| ent_dir.update(cx, |v, cx| { v.sort_dir = v.sort_dir.toggle(); cx.notify(); }))
            .child(GlAnimatedSortIcon::new(AnimatedIconProps::new("lbl-sort-ic", self.sort_dir == SortDir::Asc)).render(window, cx));
        let (prio, other) = filter_and_sort_labels(&self.labels, self.active_tab, &self.query, self.sort_field, self.sort_dir);
        let body = if self.loading && self.labels.is_empty() {
            div().p(px(SpacingScale::S5)).child(GlSkeletonLoader::new("lbl-skel").lines(6).render(cx)).into_any_element()
        } else if let Some(err) = self.error.clone() {
            let ent_retry = cx.entity().clone();
            GlAlert::new("lbl-err", err).title("Failed to load labels").variant(GlAlertVariant::Danger).dismissible(false)
                .primary_action("Retry", move |_, _, cx| ent_retry.update(cx, |v, cx| v.load_labels(cx))).render(window, cx)
        } else if prio.is_empty() && other.is_empty() {
            if !self.query.trim().is_empty() {
                GlEmptyState::new("lbl-empty-search", "No matching labels").description("Try a different search term.")
                    .illustration("empty-state/empty-search-md").mode(GlEmptyStateMode::Full).render(cx)
            } else {
                match self.active_tab {
                    LabelTab::Active => {
                        let mut es = GlEmptyState::new("lbl-empty-active", "Labels can be applied to issues and merge requests to categorize them")
                            .description("You can also star a label to make it a priority label.")
                            .illustration("empty-state/empty-labels-add-md").mode(GlEmptyStateMode::Full);
                        if can_manage {
                            let (en, eg) = (cx.entity().clone(), cx.entity().clone());
                            es = es.primary_action("New label", move |_, w, cx| en.update(cx, |v, cx| v.open_new_label_form(w, cx)))
                                .secondary_action("Generate a default set of labels", move |_, w, cx| eg.update(cx, |v, cx| v.confirm_generate_default_labels(w, cx)));
                        }
                        es.render(cx)
                    }
                    LabelTab::Archived => GlEmptyState::new("lbl-empty-arch", "No archived labels").description("Archived project labels will appear here.")
                        .illustration("empty-state/empty-labels-md").mode(GlEmptyStateMode::Full).render(cx),
                    LabelTab::Subscribed => GlEmptyState::new("lbl-empty-sub", "No subscribed labels").description("Subscribe to labels to receive notifications when they are applied.")
                        .illustration("empty-state/empty-labels-starred-md").mode(GlEmptyStateMode::Full).render(cx),
                }
            }
        } else {
            render_labels_sections(self, &prio, &other, perms, window, cx)
        };
        div().id("manage-labels-screen").size_full().flex().flex_col().items_center().px_6().pt_4().overflow_hidden()
            .child(div().w_full().max_w(px(1200.0)).flex_1().min_h_0().flex().flex_col()
                .child(div().w_full().pb(px(SpacingScale::S3)).flex().items_center().justify_between().gap_4()
                    .child(div().text_size(TypeScale::S700.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child("Labels"))
                    .child(actions))
                .child(tabs_bar)
                .child(div().py(px(SpacingScale::S3)).flex().items_center().gap(px(SpacingScale::S3))
                    .child(div().flex_1().min_w_0().child(search))
                    .child(GlButtonGroup::new().child(sort_dd).child(dir_btn).render(cx)))
                .child(div().id("lbl-scroll").flex_1().min_h_0().overflow_y_scroll().pb_6().child(body)))
            .test_support().into_any_element()
    }
}
