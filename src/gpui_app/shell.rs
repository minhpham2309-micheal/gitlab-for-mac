use gpui_kit::{
    component::{command::CommandState, ActiveTheme as _, WindowExt as _},
    div, px, AnyElement, AppContext as _, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, Styled as _,
    Subscription, TestSupportExt as _, Window,
};

use crate::nav::Screen;
use crate::prefs::{MotionMode, ThemePreference};

use super::{
    arc_spinner::ArcSpinner,
    breadcrumb::render_panel_breadcrumb,
    pajamas_theme::{
        apply_theme_for_window, studio_panel_border, studio_shell_bg, STUDIO_PANEL_RADIUS,
    },
    palette::render_palette_overlay,
    screens::{
        code_refs::{BranchesView, CommitsView, TagsView},
        groups::GroupsView, issues::IssuesView, login::LoginView,
        merge_requests::MergeRequestsView,
        ops::{console::ConsoleView, releases::ReleasesView, runners::RunnersView, schedules::SchedulesView, search::SearchView},
        overview::ProjectOverviewView, pipelines::PipelinesView, preferences::PreferencesView,
        projects::ProjectsView, repository::{file_finder::FindFileModal, RepositoryView}, todos::TodosView,
    },
    shell_actions::attach_shell_actions, shell_tab_actions::attach_login_actions,
    sidebar::render_sidebar, state::{AppEvent, AppState, TabId}, statusbar::render_status_bar,
    studio_bloom::{render_login_bloom_backdrop, render_studio_bloom_backdrop},
    studio_right_panel::render_studio_right_panel, studio_right_rail::render_studio_right_rail,
    tab_views::TabViewPool, tabbar::render_tab_bar, topbar::render_top_bar,
    update_modal::render_update_modal,
};

pub struct AppShell {
    pub(crate) state: Entity<AppState>,
    pub(crate) command_state: Entity<CommandState>,
    projects_view: Entity<ProjectsView>,
    todos_view: Entity<TodosView>,
    console_view: Entity<ConsoleView>,
    preferences_view: Entity<PreferencesView>,
    login_view: Entity<LoginView>,
    pub(crate) find_file_modal: Entity<FindFileModal>,
    tab_views: TabViewPool,
    tab_scroll: ScrollHandle,
    pub(crate) palette_open: bool,
    pub(crate) right_panel_open: bool,
    pub(crate) focus_handle: FocusHandle,
    _subs: Vec<Subscription>,
}

impl Focusable for AppShell {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle { self.focus_handle.clone() }
}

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
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        apply_theme_for_window(&state.read(cx).prefs.clone(), window.appearance(), cx);
        let s = &state;
        let sub_obs = cx.observe(s, |_, _, cx| cx.notify());
        let sub_app = cx.observe_window_appearance(window, |this, w, cx| {
            let p = this.state.read(cx).prefs.clone();
            if p.theme_preference() == ThemePreference::Auto {
                apply_theme_for_window(&p, w.appearance(), cx);
            }
        });
        let sub_ev = cx.subscribe_in(s, window, |this, _, ev: &AppEvent, w, cx| match ev {
            AppEvent::HostChanged { .. } => {
                this.tab_views.clear();
                w.close_all_dialogs(cx);
                this.close_palette_only(w, cx);
                this.tab_views.reconcile_and_ensure(&this.state, w, cx);
                cx.notify();
            }
            AppEvent::TabActiveChanged { active: false, .. } => {
                w.close_all_dialogs(cx);
                this.close_palette_only(w, cx);
            }
            AppEvent::TabScreenChanged { tab_id, .. } => {
                if *tab_id == this.state.read(cx).active_tab_id {
                    w.close_all_dialogs(cx);
                    this.close_palette_only(w, cx);
                }
                this.tab_views.reconcile_and_ensure(&this.state, w, cx);
                cx.notify();
            }
            AppEvent::TabsChanged | AppEvent::TabActiveChanged { active: true, .. } | AppEvent::TabProjectChanged { .. } => {
                this.tab_views.reconcile_and_ensure(&this.state, w, cx);
                cx.notify();
            }
            _ => {}
        });
        let sub_act = cx.observe_window_activation(window, |this, _, cx| {
            if this.state.read(cx).prefs.motion_mode() == MotionMode::System {
                let before = cx.reduce_motion();
                gpui_kit::base::apply_system_reduce_motion(cx);
                if cx.reduce_motion() != before {
                    cx.refresh_windows();
                }
            }
        });
        let mut tab_views = TabViewPool::default();
        tab_views.reconcile_and_ensure(s, window, cx);
        Self {
            command_state: cx.new(|cx| CommandState::new(window, cx)),
            projects_view: cx.new(|cx| ProjectsView::new(s.clone(), window, cx)),
            todos_view: cx.new(|cx| TodosView::new(s.clone(), window, cx)),
            console_view: cx.new(|cx| ConsoleView::new(s.clone(), window, cx)),
            preferences_view: cx.new(|cx| PreferencesView::new(s.clone(), window, cx)),
            login_view: cx.new(|cx| LoginView::new(s.clone(), window, cx)),
            find_file_modal: cx.new(|cx| FindFileModal::new(s.clone(), window, cx)),
            tab_views, tab_scroll: ScrollHandle::new(), palette_open: false, right_panel_open: false,
            focus_handle: cx.focus_handle(), state, _subs: vec![sub_obs, sub_app, sub_ev, sub_act],
        }
    }

    pub fn is_palette_open(&self) -> bool { self.palette_open }
    pub fn is_right_panel_open(&self) -> bool { self.right_panel_open }
    pub fn is_find_file_open(&self, cx: &gpui_kit::App) -> bool { self.find_file_modal.read(cx).is_open() }
    pub fn has_overlay_open(&self, cx: &gpui_kit::App) -> bool {
        self.palette_open || self.is_find_file_open(cx) || self.state.read(cx).update.modal_open
    }
    pub fn state(&self) -> &Entity<AppState> { &self.state }
    pub fn tab_view_pool_len(&self) -> usize { self.tab_views.len() }
    pub fn has_tab_views_for(&self, id: TabId) -> bool { self.tab_views.contains(id) }
    pub fn projects_view(&self) -> &Entity<ProjectsView> { &self.projects_view }
    pub fn todos_view(&self) -> &Entity<TodosView> { &self.todos_view }
    pub fn console_view(&self) -> &Entity<ConsoleView> { &self.console_view }

    shell_ensure_views!(
        (ensure_overview_view, ensure_overview, ProjectOverviewView),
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

    fn render_screen_body(&self, cx: &Context<Self>) -> AnyElement {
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
            return div().id("tab-restoring-placeholder").size_full().flex().items_center().justify_center().gap_2()
                .text_xs().text_color(cx.theme().muted_foreground)
                .child(ArcSpinner::new().small()).child("Restoring repository…").test_support().into_any_element();
        }
        self.tab_views.get(tab_id).and_then(|v| v.render_screen(screen)).unwrap_or_else(|| {
            div().id("tab-loading-placeholder").size_full().flex().items_center().justify_center()
                .text_xs().text_color(cx.theme().muted_foreground).child("Loading view…").into_any_element()
        })
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (dark, panel_bg, fg) = (cx.theme().is_dark(), cx.theme().background, cx.theme().foreground);
        let update_modal = self.state.read(cx).update.modal_open.then(|| render_update_modal(&self.state, cx));
        let root = div().id("glab-app-shell").track_focus(&self.focus_handle).relative()
            .size_full().overflow_hidden().flex().flex_col().bg(studio_shell_bg(dark)).text_color(fg);

        if !self.state.read(cx).is_authenticated() {
            if self.state.read(cx).active_host.is_none() { self.tab_views.clear(); }
            return attach_login_actions(root, cx)
                .child(render_login_bloom_backdrop())
                .child(self.login_view.clone())
                .children(update_modal);
        }

        let ensured = self.tab_views.ensure_active_for_render(&self.state, window, cx);
        if ensured.replay.is_some() || !ensured.evicted.is_empty() {
            cx.defer_in(window, move |this, _, cx| {
                this.state.update(cx, |s, cx| {
                    if let Some((tid, cmd)) = ensured.replay
                        && cmd.queueable_target_screen().is_some_and(|sc| s.is_tab_screen_active(tid, sc))
                    { s.dispatch_command_to_tab(tid, cmd, cx); }
                    for id in ensured.evicted { s.clear_tab_summary_on_evict(id); }
                });
            });
        }
        let bloom = render_studio_bloom_backdrop(self.right_panel_open, window, cx);
        let (sidebar, top_bar, tab_bar, panel_breadcrumb, status_bar) = (
            render_sidebar(&self.state, cx),
            render_top_bar(&self.state, window, cx),
            render_tab_bar(&self.state, &self.tab_scroll, &self.focus_handle, cx),
            render_panel_breadcrumb(&self.state, cx),
            render_status_bar(self.state.read(cx), cx),
        );
        let weak_rail = cx.entity().downgrade();
        let right_rail = render_studio_right_rail(&self.state, self.right_panel_open, move |_, cx| {
            let _ = weak_rail.update(cx, |this, cx| this.toggle_right_panel(cx));
        }, cx);
        let right_panel = self.right_panel_open.then(|| {
            let weak = cx.entity().downgrade();
            render_studio_right_panel(&self.state, move |_, cx| {
                let _ = weak.update(cx, |this, cx| this.toggle_right_panel(cx));
            }, cx)
        });
        let palette = self.palette_open.then(|| {
            let weak = cx.entity().downgrade();
            render_palette_overlay(&self.command_state, &self.state, move |w, cx| {
                let _ = weak.update(cx, |this, cx| this.close_palette_only(w, cx));
            }, cx)
        });
        let main_panel = div().id("studio-main-panel").flex_1().min_w_0().min_h_0()
            .rounded(px(STUDIO_PANEL_RADIUS)).border_1().border_color(studio_panel_border(dark))
            .bg(panel_bg).overflow_hidden().flex().flex_col()
            .children(panel_breadcrumb)
            .child(div().flex_1().min_w_0().min_h_0().flex().flex_col().child(self.render_screen_body(cx)))
            .test_support();
        let panels = div().flex_1().min_w_0().min_h_0().pb_1p5().flex().flex_row().gap_2()
            .child(main_panel).children(right_panel);
        attach_shell_actions(root, cx)
            .child(bloom).child(top_bar).child(tab_bar)
            .child(div().flex_1().min_h_0().flex().flex_row().child(sidebar).child(panels).child(right_rail))
            .child(status_bar).child(self.find_file_modal.clone()).children(update_modal).children(palette)
    }
}
