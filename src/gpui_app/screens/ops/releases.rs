use std::collections::HashSet;
use std::time::Instant;

use gpui_kit::{
    base::StyledExt as _,
    component::{
        button::{Button, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
        ActiveTheme as _, Icon, IconName, Sizable as _,
    },
    div, px, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, TestSupportExt as _, Window,
};

use crate::gitlab::{sort_releases, Release, ReleaseSortField, SortDir};
use crate::gpui_app::pajamas::{
    components::{GlEmptyState, GlEmptyStateMode},
    loading::GlSkeletonLoader,
};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::markdown::MarkdownProjectContext;
use super::super::super::safe_url::safe_open_url;
use super::super::super::state::{AppEvent, AppState, ScreenCommand, TabId, SWR_REVALIDATE_AGE};
use super::releases_card::render_release_card;

pub struct ReleasesView {
    pub(super) state: Entity<AppState>,
    pub(super) tab_id: TabId,
    releases: Vec<Release>,
    sort_field: ReleaseSortField,
    sort_dir: SortDir,
    pub(super) collapsed_assets: HashSet<String>,
    loading: bool,
    task: Option<Task<()>>,
    last_loaded_at: Option<Instant>,
    dirty: bool,
    _sub: Subscription,
}

impl ReleasesView {
    pub fn new(state: Entity<AppState>, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _sub = cx.subscribe_in(&state, window, |this, _, ev: &AppEvent, _, cx| match ev {
            AppEvent::HostChanged { .. } => this.reset(cx),
            AppEvent::ProjectInvalidated { host_epoch, project_id, scope } if scope.releases || scope.repo => {
                let st = this.state.read(cx);
                if st.host_epoch == *host_epoch && st.tab(this.tab_id).and_then(|t| t.project_id()) == Some(*project_id) {
                    this.dirty = true;
                    if st.is_tab_screen_active(this.tab_id, Screen::Releases) { this.revalidate(cx); }
                }
            }
            AppEvent::TabProjectChanged { tab_id, .. } if *tab_id == this.tab_id => {
                this.reset(cx);
                if this.state.read(cx).is_tab_screen_active(this.tab_id, Screen::Releases) { this.load(cx); }
            }
            AppEvent::TabScreenChanged { tab_id, screen } if *tab_id == this.tab_id && *screen == Screen::Releases => {
                if this.state.read(cx).is_tab_screen_active(this.tab_id, Screen::Releases) { this.revalidate(cx); }
            }
            AppEvent::TabActiveChanged { tab_id, active: true } if *tab_id == this.tab_id => {
                if this.state.read(cx).is_tab_screen_active(this.tab_id, Screen::Releases) { this.revalidate(cx); }
            }
            AppEvent::TabCommand { tab_id, cmd: ScreenCommand::Refresh }
                if *tab_id == this.tab_id && this.state.read(cx).is_tab_screen_active(this.tab_id, Screen::Releases) =>
            {
                this.load(cx);
            }
            _ => {}
        });
        cx.defer_in(window, |view, _, cx| {
            if view.state.read(cx).is_tab_screen_active(view.tab_id, Screen::Releases) { view.revalidate(cx); }
        });
        Self {
            state, tab_id, releases: Vec::new(), sort_field: ReleaseSortField::ReleasedAt,
            sort_dir: SortDir::Desc, collapsed_assets: HashSet::new(), loading: false, task: None,
            last_loaded_at: None, dirty: false, _sub,
        }
    }

    fn revalidate(&mut self, cx: &mut Context<Self>) {
        if !self.loading && (self.releases.is_empty() || self.dirty || self.last_loaded_at.is_none_or(|t| t.elapsed() >= SWR_REVALIDATE_AGE)) {
            self.dirty = false;
            self.load(cx);
        }
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        (self.task, self.loading, self.last_loaded_at, self.dirty) = (None, false, None, false);
        self.releases.clear();
        self.collapsed_assets.clear();
        cx.notify();
    }

    pub fn set_fixture_data(&mut self, releases: Vec<Release>, cx: &mut Context<Self>) {
        (self.releases, self.loading) = (releases, false);
        self.collapsed_assets.clear(); cx.notify();
    }
    pub fn is_assets_collapsed(&self, tag: &str) -> bool { self.collapsed_assets.contains(tag) }
    pub(super) fn toggle_assets(&mut self, tag: String, cx: &mut Context<Self>) {
        if !self.collapsed_assets.remove(&tag) { self.collapsed_assets.insert(tag); }
        cx.notify();
    }
    pub fn set_sort_field(&mut self, field: ReleaseSortField, cx: &mut Context<Self>) {
        if self.sort_field != field { self.sort_field = field; cx.notify(); }
    }
    pub fn toggle_sort_dir(&mut self, cx: &mut Context<Self>) { self.sort_dir = self.sort_dir.toggle(); cx.notify(); }

    fn load(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.loading = true;
        cx.notify();
        self.task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move { client.releases(project.id).await.map_err(|e| e.to_string()) }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                v.loading = false;
                match res {
                    Ok(Ok(items)) => { v.releases = items; v.last_loaded_at = Some(Instant::now()); }
                    Ok(Err(err)) | Err(err) => v.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
                cx.notify();
            });
        }));
    }
}

impl Render for ReleasesView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (md_ctx, client, project_web) = {
            let st = self.state.read(cx);
            (
                MarkdownProjectContext::from_tab(st, self.tab_id, cx),
                st.gitlab.clone(),
                st.tab(self.tab_id).and_then(|t| t.project.as_ref()).map(|p| p.web_url.clone()).filter(|u| !u.is_empty()),
            )
        };
        let ordered = sort_releases(&self.releases, self.sort_field, self.sort_dir);
        let sort_field = self.sort_field;
        let sort_icon = match self.sort_dir { SortDir::Desc => IconName::SortDescending, SortDir::Asc => IconName::SortAscending };
        let weak = cx.entity().downgrade();

        let cards: Vec<_> = ordered.iter().enumerate().map(|(ix, rel)| {
            render_release_card(ix, rel, self.is_assets_collapsed(&rel.tag_name), md_ctx.clone(), client.as_ref(), &self.state, cx)
        }).collect();

        let theme = cx.theme();
        let header = div().w_full().pb_4().flex().items_center().justify_between().gap_4()
            .child(div().text_2xl().font_bold().text_color(theme.foreground).child("Releases"))
            .child(
                div().flex().items_center().gap_1p5().flex_shrink_0()
                    .child(Button::new("rel-sort-field").outline().small().label(format!("{} ▾", sort_field.label()))
                        .dropdown_menu(move |mut menu, _, _| {
                            for f in ReleaseSortField::ALL {
                                let w = weak.clone();
                                menu = menu.item(PopupMenuItem::new(f.label()).checked(sort_field == f).on_click(move |_, _, cx| {
                                    let _ = w.update(cx, |v, cx| v.set_sort_field(f, cx));
                                }));
                            }
                            menu
                        }))
                    .child(Button::new("rel-sort-dir").outline().small().icon(Icon::new(sort_icon).size_3p5())
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_sort_dir(cx))))
                    .child(Button::new("rel-reload").outline().small().icon(Icon::new(IconName::RefreshCw).size_3p5())
                        .on_click(cx.listener(|this, _, _, cx| this.load(cx))))
                    .children(project_web.map(|u| {
                        let url = format!("{}/-/releases", u.trim_end_matches('/'));
                        Button::new("rel-open-web").ghost().small().icon(Icon::new(IconName::ExternalLink).size_3p5())
                            .on_click(move |_, _, _| { let _ = safe_open_url(&url); })
                    })),
            );

        let body = if cards.is_empty() {
            let inner = if self.loading {
                GlSkeletonLoader::new("rel-skel").lines(4).render(cx)
            } else {
                GlEmptyState::new("rel-empty-state", "No releases yet.")
                    .description("Create a tag or release to publish downloadable artifacts.")
                    .illustration("empty-state/empty-projects-md").mode(GlEmptyStateMode::Compact).render(cx)
            };
            div().id("releases-empty").py_8().w_full().child(inner).test_support().into_any_element()
        } else {
            div().w_full().flex().flex_col().gap_4().pb_6().children(cards).into_any_element()
        };

        div().id("releases-screen").size_full().flex().flex_col().items_center().px_6().pt_3().overflow_hidden()
            .child(
                div().w_full().max_w(px(1200.)).flex_1().min_h_0().flex().flex_col()
                    .child(header)
                    .child(div().id("releases-scroll").flex_1().min_h_0().overflow_y_scroll().pr_1().child(body)),
            )
            .test_support()
    }
}
