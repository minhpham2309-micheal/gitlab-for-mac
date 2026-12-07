use std::time::Instant;

use gpui_kit::{
    div, px, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, TestSupportExt as _, Window,
};

use crate::gitlab::{ActivityFilterTab, ProjectEvent};
use crate::nav::Screen;

use super::super::super::pajamas::{
    components::{
        GlAlert, GlAlertVariant, GlButton, GlButtonCategory, GlButtonSize, GlEmptyState,
        GlEmptyStateMode, GlKeysetPagination, GlScrollableTabs, GlTab,
    },
    foundations::{FontWeightToken, SpacingScale, TypeScale},
    loading::GlSkeletonLoader,
    tokens::ActivePajamasTokens as _,
};
use super::super::super::state::{AppEvent, AppState, TabId};
use super::activity_model::{activity_web_url, rss_feed_url};
use super::activity_row::render_activity_row;
use super::open_gitlab_url_with_feedback;

pub(super) const ACTIVITY_PER_PAGE: usize = 20;

pub struct ActivityView {
    pub(super) state: Entity<AppState>,
    pub(super) tab_id: TabId,
    pub(super) filter: ActivityFilterTab,
    pub(super) page: usize,
    pub(super) next_page: Option<usize>,
    pub(super) events: Vec<ProjectEvent>,
    pub(super) loading: bool,
    pub(super) error: Option<String>,
    pub(super) req_seq: u64,
    pub(super) last_loaded_at: Option<Instant>,
    pub(super) dirty: bool,
    pub(super) load_task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl ActivityView {
    pub fn new(state: Entity<AppState>, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sub = cx.subscribe_in(&state, window, |this, _, ev: &AppEvent, _, cx| {
            this.handle_app_event(ev, cx);
        });
        cx.defer_in(window, |view, _, cx| {
            if view.state.read(cx).is_tab_screen_active(view.tab_id, Screen::Activity) {
                view.sync_web_url(cx);
                view.load_page(1, cx);
            }
        });
        Self {
            state, tab_id, filter: ActivityFilterTab::All, page: 1, next_page: None,
            events: Vec::new(), loading: false, error: None, req_seq: 0,
            last_loaded_at: None, dirty: false, load_task: None, _subs: vec![sub],
        }
    }

    pub fn active_filter(&self) -> ActivityFilterTab { self.filter }
    pub fn event_count(&self) -> usize { self.events.len() }

    pub fn set_fixture_events(&mut self, filter: ActivityFilterTab, events: Vec<ProjectEvent>, cx: &mut Context<Self>) {
        (self.filter, self.events, self.loading, self.error) = (filter, events, false, None);
        cx.notify();
    }
}

impl Render for ActivityView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (project, client) = {
            let st = self.state.read(cx);
            (st.tab(self.tab_id).and_then(|t| t.project.clone()), st.gitlab.clone())
        };
        let Some(project) = project else {
            return div().id("manage-activity-empty-proj").size_full().flex().items_center().justify_center()
                .child(GlEmptyState::new("act-no-proj", "Select a project")
                    .description("Choose a project to view its activity feed.")
                    .illustration("empty-state/empty-activity-md").mode(GlEmptyStateMode::Full).render(cx))
                .into_any_element();
        };

        let t = cx.pajamas();
        let mut actions = div().flex().items_center().gap(px(SpacingScale::S2));
        if let (Some(feed), Some(gl)) = (rss_feed_url(&project.web_url), client.as_ref()) {
            let (origin, token, st_rss) = (gl.origin().clone(), gl.auth().token.clone(), self.state.clone());
            actions = actions.child(
                GlButton::new("act-rss").icon("rss").label("Subscribe")
                    .category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                    .on_click(move |_, w, cx| open_gitlab_url_with_feedback(&feed, &origin, &token, &st_rss, w, cx)).render(cx),
            );
        }
        let ent_ref = cx.entity().clone();
        actions = actions.child(
            GlButton::new("act-refresh").icon("retry").category(GlButtonCategory::Secondary)
                .size(GlButtonSize::Small).loading(self.loading)
                .on_click(move |_, _, cx| ent_ref.update(cx, |v, cx| v.load_page(v.page, cx))).render(cx),
        );
        if let (Some(web), Some(gl)) = (activity_web_url(&project.web_url), client.as_ref()) {
            let (origin, token, st_web) = (gl.origin().clone(), gl.auth().token.clone(), self.state.clone());
            actions = actions.child(
                GlButton::new("act-open-web").icon("external-link").category(GlButtonCategory::Secondary)
                    .size(GlButtonSize::Small)
                    .on_click(move |_, w, cx| open_gitlab_url_with_feedback(&web, &origin, &token, &st_web, w, cx)).render(cx),
            );
        }

        let tabs: Vec<GlTab> = ActivityFilterTab::ALL.iter().map(|ft| GlTab::new(ft.id(), ft.label())).collect();
        let ent_tab = cx.entity().clone();
        let tab_bar = GlScrollableTabs::new("act-tabs", tabs, self.filter.index())
            .on_select(move |ix, _, _, cx| {
                if let Some(&ft) = ActivityFilterTab::ALL.get(ix) {
                    ent_tab.update(cx, |v, cx| v.select_filter(ft, cx));
                }
            }).render(window, cx);

        let body = if self.loading && self.events.is_empty() {
            div().p(px(SpacingScale::S5)).child(GlSkeletonLoader::new("act-skel").lines(6).render(cx)).into_any_element()
        } else if let Some(err) = self.error.clone() {
            let ent_retry = cx.entity().clone();
            div().p(px(SpacingScale::S4)).child(
                GlAlert::new("act-err", err).title("Failed to load activity").variant(GlAlertVariant::Danger)
                    .dismissible(false).primary_action("Retry", move |_, _, cx| ent_retry.update(cx, |v, cx| v.load_page(v.page, cx)))
                    .render(window, cx),
            ).into_any_element()
        } else if self.events.is_empty() {
            GlEmptyState::new("act-empty", "No activity found")
                .description("There are no events matching this filter yet.")
                .illustration("empty-state/empty-activity-md").mode(GlEmptyStateMode::Full).render(cx)
        } else {
            let mut list = div().flex().flex_col().w_full();
            for (idx, ev) in self.events.iter().enumerate() {
                list = list.child(render_activity_row(idx, ev, &project, client.as_ref(), &self.state, cx));
            }
            if self.page > 1 || self.next_page.is_some() {
                let (ent_p, ent_n, cur_page, next_p) = (cx.entity().clone(), cx.entity().clone(), self.page, self.next_page);
                list = list.child(
                    div().w_full().py(px(SpacingScale::S4)).flex().justify_center().child(
                        GlKeysetPagination::new("act-pager", cur_page > 1, next_p.is_some())
                            .on_prev(move |_, _, cx| ent_p.update(cx, |v, cx| v.load_page(cur_page.saturating_sub(1).max(1), cx)))
                            .on_next(move |_, _, cx| if let Some(np) = next_p { ent_n.update(cx, |v, cx| v.load_page(np, cx)); })
                            .render(cx),
                    ),
                );
            }
            list.into_any_element()
        };

        div().id("manage-activity-screen").size_full().flex().flex_col().items_center().px_6().pt_4().overflow_hidden()
            .child(div().w_full().max_w(px(1200.0)).flex_1().min_h_0().flex().flex_col()
                .child(div().w_full().pb(px(SpacingScale::S3)).flex().items_center().justify_between().gap_4()
                    .child(div().text_size(TypeScale::S700.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child("Activity"))
                    .child(actions))
                .child(tab_bar)
                .child(div().id("act-scroll").flex_1().min_h_0().overflow_y_scroll().child(body)))
            .test_support().into_any_element()
    }
}
