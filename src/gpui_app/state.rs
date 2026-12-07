use gpui_kit::{Context, EventEmitter, Task};

use crate::config::HostAuth;
use crate::gitlab::realtime::{RealtimeHub, SubscriptionLease};
use crate::gitlab::{GitLab, Project, User};
use crate::nav::{NavSection, Screen};
use crate::prefs::{self, Prefs};

pub use super::state_auth::AuthUiState;
pub use super::state_invalidation::{ProjectInvalidation, SWR_REVALIDATE_AGE};
pub use super::state_types::{AppEvent, LabelFormBreadcrumb, ScreenCommand, ScreenContextSummary};
pub use super::state_updater::{UpdatePhase, UpdateUiState};
pub use super::tabs::{ClosedTabSnapshot, TabCounts, TabId, TabRecord};

pub struct AppState {
    pub hosts: Vec<HostAuth>,
    pub active_host: Option<HostAuth>,
    pub gitlab: Option<GitLab>,
    pub realtime: Option<RealtimeHub>,
    pub current_user: Option<User>,
    pub projects: Vec<Project>,
    pub tabs: Vec<TabRecord>,
    pub active_tab_id: TabId,
    pub(super) next_tab_id: u64,
    pub(super) access_seq: u64,
    pub closed_tabs: Vec<ClosedTabSnapshot>,
    pub nav_open: u8,
    pub pinned_open: bool,
    pub sidebar_collapsed: bool,
    pub theme_dark: bool,
    pub prefs: Prefs,
    pub persist_prefs: bool,
    pub offline_mode: bool,
    pub status: String,
    pub busy: bool,
    pub host_epoch: u64,
    pub todos_count: Option<u32>,
    pub auth: AuthUiState,
    pub update: UpdateUiState,
    pub(super) host_load_task: Option<Task<()>>,
    pub(super) todos_task: Option<Task<()>>,
    pub(super) auth_task: Option<Task<()>>,
    pub(super) update_task: Option<Task<()>>,
    pub(super) user_rt_lease: Option<SubscriptionLease>,
    pub(super) user_rt_user_id: Option<u64>,
    pub(super) user_rt_task: Option<Task<()>>,
    pub(super) user_rt_debounce: Option<Task<()>>,
}

impl EventEmitter<AppEvent> for AppState {}

impl AppState {
    pub fn from_parts(
        hosts: Vec<HostAuth>,
        active_host: Option<HostAuth>,
        projects: Vec<Project>,
        prefs: Prefs,
        status: impl Into<String>,
    ) -> Self {
        let gitlab = active_host.as_ref().and_then(|h| GitLab::new(h.clone()).ok());
        let theme_dark = prefs.theme_mode.as_deref() != Some("light");
        let sidebar_collapsed = prefs.sidebar_collapsed;
        let nav_open = NavSection::ALL.iter().fold(0u8, |acc, s| acc | s.bit());
        Self {
            hosts,
            active_host,
            gitlab,
            realtime: None,
            current_user: None,
            projects,
            tabs: vec![TabRecord::new_launcher(TabId(1), 1)],
            active_tab_id: TabId(1),
            next_tab_id: 2,
            access_seq: 1,
            closed_tabs: Vec::new(),
            nav_open,
            pinned_open: true,
            sidebar_collapsed,
            theme_dark,
            prefs,
            persist_prefs: false,
            offline_mode: true,
            status: status.into(),
            busy: false,
            host_epoch: 1,
            todos_count: None,
            auth: AuthUiState::default(),
            update: UpdateUiState::detect(),
            host_load_task: None,
            todos_task: None,
            auth_task: None,
            update_task: None,
            user_rt_lease: None,
            user_rt_user_id: None,
            user_rt_task: None,
            user_rt_debounce: None,
        }
    }

    pub fn active_tab(&self) -> &TabRecord {
        self.tabs.iter().find(|t| t.id == self.active_tab_id).unwrap_or(&self.tabs[0])
    }

    pub fn active_tab_mut(&mut self) -> &mut TabRecord {
        let idx = self.tab_index(self.active_tab_id).unwrap_or(0);
        &mut self.tabs[idx]
    }

    pub fn tab(&self, id: TabId) -> Option<&TabRecord> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn tab_mut(&mut self, id: TabId) -> Option<&mut TabRecord> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn tab_index(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    pub fn is_tab_active(&self, tab_id: TabId) -> bool {
        self.is_authenticated() && self.active_tab_id == tab_id
    }

    pub fn is_tab_screen_active(&self, tab_id: TabId, screen: Screen) -> bool {
        self.is_tab_active(tab_id) && self.tab(tab_id).is_some_and(|t| t.screen == screen)
    }

    pub fn is_confirm_context_valid(
        &self,
        host_epoch: u64,
        tab_id: TabId,
        project_epoch: u64,
        screen: Screen,
    ) -> bool {
        self.is_authenticated()
            && self.host_epoch == host_epoch
            && self.active_tab_id == tab_id
            && self.tab(tab_id).is_some_and(|t| t.project_epoch == project_epoch && t.screen == screen)
    }

    pub fn is_busy(&self) -> bool {
        self.busy || self.active_tab().busy
    }

    pub fn project_has_tab(&self, project_id: u64) -> bool {
        self.tabs.iter().any(|t| t.project_id() == Some(project_id))
    }

    pub fn select_host(&mut self, hostname: &str, cx: &mut Context<Self>) {
        let Some(host) = self.hosts.iter().find(|h| h.hostname == hostname).cloned() else {
            self.status = format!("Unknown host {hostname}");
            cx.notify();
            return;
        };
        let client = match GitLab::new(host.clone()) {
            Ok(client) => client,
            Err(err) => {
                self.status = err.to_string();
                cx.notify();
                return;
            }
        };
        self.snapshot_active_host_tabs();
        self.clear_session_state(cx);
        self.active_host = Some(host.clone());
        self.gitlab = Some(client);
        self.rebuild_realtime_hub_silent();
        self.restore_host_tabs_for(&host, cx);
        self.prefs.host = Some(hostname.to_string());
        self.prefs.project = None;
        self.save_prefs();
        self.status = format!("Switched to {hostname}");
        cx.emit(AppEvent::HostChanged { epoch: self.host_epoch });
        cx.emit(AppEvent::TabsChanged);
        self.refresh_host_data(cx);
        cx.notify();
    }

    pub fn section_open(&self, section: NavSection) -> bool {
        self.nav_open & section.bit() != 0
    }

    pub fn reveal_nav(&mut self) {
        if let Some(section) = NavSection::of(self.active_tab().screen) {
            self.nav_open |= section.bit();
        }
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        self.prefs.sidebar_collapsed = self.sidebar_collapsed;
        self.save_prefs();
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) -> Prefs {
        self.theme_dark = !self.theme_dark;
        self.prefs.theme_mode = Some(if self.theme_dark { "dark" } else { "light" }.into());
        self.save_prefs();
        cx.emit(AppEvent::PrefsChanged);
        cx.notify();
        self.prefs.clone()
    }

    pub fn set_status(&mut self, status: impl Into<String>, cx: &mut Context<Self>) {
        self.status = status.into();
        cx.notify();
    }

    pub fn save_prefs(&self) {
        if self.persist_prefs {
            prefs::save(&self.prefs);
        }
    }
}
