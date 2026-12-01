use gpui_kit::Context;

use crate::nav::Screen;

use super::state::AppState;
use super::state_types::AppEvent;
use super::tabs::{replay_command_for_target, ClosedTabSnapshot, TabId, TabRecord, MAX_CLOSED_TABS};

impl AppState {
    pub(super) fn alloc_tab_id(&mut self) -> TabId {
        let id = TabId(self.next_tab_id);
        self.next_tab_id = self.next_tab_id.wrapping_add(1).max(1);
        id
    }

    pub(super) fn next_access_seq(&mut self) -> u64 {
        self.access_seq = self.access_seq.wrapping_add(1).max(1);
        self.access_seq
    }

    fn push_closed_snapshot(&mut self, snap: ClosedTabSnapshot) {
        self.closed_tabs.push(snap);
        if self.closed_tabs.len() > MAX_CLOSED_TABS {
            self.closed_tabs.remove(0);
        }
    }

    pub fn open_new_tab(&mut self, cx: &mut Context<Self>) -> TabId {
        let old_id = self.active_tab_id;
        let new_id = self.alloc_tab_id();
        let seq = self.next_access_seq();
        let insert_ix = self.tab_index(old_id).map(|i| i + 1).unwrap_or(self.tabs.len());
        self.tabs.insert(insert_ix, TabRecord::new_launcher(new_id, seq));
        self.active_tab_id = new_id;
        self.reveal_nav();
        cx.emit(AppEvent::TabActiveChanged { tab_id: old_id, active: false });
        cx.emit(AppEvent::TabActiveChanged { tab_id: new_id, active: true });
        cx.emit(AppEvent::TabScreenChanged { tab_id: new_id, screen: Screen::Projects });
        cx.emit(AppEvent::TabsChanged);
        cx.notify();
        new_id
    }

    pub fn activate_tab(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        if self.active_tab_id == tab_id || self.tab_index(tab_id).is_none() {
            return;
        }
        let old_id = self.active_tab_id;
        let seq = self.next_access_seq();
        self.active_tab_id = tab_id;
        if let Some(tab) = self.tab_mut(tab_id) {
            tab.last_accessed_seq = seq;
            self.prefs.project = tab.project.as_ref().map(|p| p.path_with_namespace.clone());
        }
        self.reveal_nav();
        self.snapshot_active_host_tabs();
        self.save_prefs();
        cx.emit(AppEvent::TabActiveChanged { tab_id: old_id, active: false });
        cx.emit(AppEvent::TabActiveChanged { tab_id, active: true });
        cx.emit(AppEvent::TabsChanged);
        cx.notify();
    }

    pub fn select_tab_by_index(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.get(idx).map(|t| t.id) {
            self.activate_tab(id, cx);
        }
    }

    pub fn select_last_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.last().map(|t| t.id) {
            self.activate_tab(id, cx);
        }
    }

    pub fn cycle_tab(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.tabs.len() <= 1 {
            return;
        }
        let len = self.tabs.len() as isize;
        let cur = self.tab_index(self.active_tab_id).unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(len) as usize;
        if let Some(id) = self.tabs.get(next).map(|t| t.id) {
            self.activate_tab(id, cx);
        }
    }

    pub fn close_tab(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        self.remove_tab_preserving_non_empty(tab_id, true, cx);
    }

    pub fn close_other_tabs(&mut self, keep_id: TabId, cx: &mut Context<Self>) {
        if self.tab_index(keep_id).is_none() {
            return;
        }
        if self.active_tab_id != keep_id {
            self.activate_tab(keep_id, cx);
        }
        let to_close: Vec<TabId> = self.tabs.iter().filter(|t| t.id != keep_id).map(|t| t.id).collect();
        for id in to_close {
            self.remove_tab_preserving_non_empty(id, true, cx);
        }
    }

    pub fn close_tabs_to_right(&mut self, anchor_id: TabId, cx: &mut Context<Self>) {
        let Some(anchor_ix) = self.tab_index(anchor_id) else {
            return;
        };
        let to_close: Vec<TabId> = self.tabs.iter().skip(anchor_ix + 1).map(|t| t.id).collect();
        if to_close.contains(&self.active_tab_id) {
            self.activate_tab(anchor_id, cx);
        }
        for id in to_close {
            self.remove_tab_preserving_non_empty(id, true, cx);
        }
    }

    pub(super) fn remove_tab_preserving_non_empty(
        &mut self,
        tab_id: TabId,
        record_closed: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.tab_index(tab_id) else {
            return;
        };
        if self.tabs.len() == 1 {
            if self.tabs[0].is_blank_launcher() {
                return;
            }
            if record_closed && let Some(snap) = self.tabs[0].to_closed_snapshot() {
                self.push_closed_snapshot(snap);
            }
            let new_id = self.alloc_tab_id();
            let seq = self.next_access_seq();
            self.tabs[0] = TabRecord::new_launcher(new_id, seq);
            self.active_tab_id = new_id;
            self.prefs.project = None;
            self.reveal_nav();
            self.snapshot_active_host_tabs();
            self.save_prefs();
            cx.emit(AppEvent::TabActiveChanged { tab_id, active: false });
            cx.emit(AppEvent::TabActiveChanged { tab_id: new_id, active: true });
            cx.emit(AppEvent::TabScreenChanged { tab_id: new_id, screen: Screen::Projects });
            cx.emit(AppEvent::TabsChanged);
            cx.notify();
            return;
        }
        let removed = self.tabs.remove(ix);
        if record_closed && let Some(snap) = removed.to_closed_snapshot() {
            self.push_closed_snapshot(snap);
        }
        if self.active_tab_id == tab_id {
            let next_ix = ix.min(self.tabs.len() - 1);
            let next_id = self.tabs[next_ix].id;
            let seq = self.next_access_seq();
            self.active_tab_id = next_id;
            self.tabs[next_ix].last_accessed_seq = seq;
            self.prefs.project = self.tabs[next_ix].project.as_ref().map(|p| p.path_with_namespace.clone());
            self.reveal_nav();
            cx.emit(AppEvent::TabActiveChanged { tab_id, active: false });
            cx.emit(AppEvent::TabActiveChanged { tab_id: next_id, active: true });
        }
        self.snapshot_active_host_tabs();
        self.save_prefs();
        cx.emit(AppEvent::TabsChanged);
        cx.notify();
    }

    pub fn reopen_closed_tab(&mut self, cx: &mut Context<Self>) -> Option<TabId> {
        let snap = self.closed_tabs.pop()?;
        if let Some(existing) = self.tabs.iter().find(|t| t.project_id() == Some(snap.saved.project_id)).map(|t| t.id) {
            self.activate_tab(existing, cx);
            return Some(existing);
        }
        let old_id = self.active_tab_id;
        let replace_blank = self.tabs.len() == 1 && self.tabs[0].is_blank_launcher();
        let new_id = self.alloc_tab_id();
        let seq = self.next_access_seq();
        let tab = if let Some(project) = snap.project {
            let pid = project.id;
            let mut rec = TabRecord::new_launcher(new_id, seq);
            rec.summary.active_web_url = Some(project.web_url.clone());
            rec.project = Some(project);
            rec.screen = snap.screen;
            rec.active_ref = snap.active_ref;
            rec.active_group_path = snap.active_group_path;
            rec.history = snap.history;
            if let Some(cmd) = replay_command_for_target(pid, rec.screen, &rec.history.current().target)
                && let Some(target_screen) = cmd.queueable_target_screen()
            {
                rec.pending_screen_cmd = Some((target_screen, cmd));
            }
            rec
        } else {
            TabRecord::from_pending_restore(new_id, snap.saved, seq)
        };
        let (screen, has_proj) = (tab.screen, tab.project.is_some());
        self.prefs.project = tab.project.as_ref().map(|p| p.path_with_namespace.clone());
        if replace_blank {
            self.tabs[0] = tab;
        } else {
            let ix = self.tab_index(old_id).map(|i| i + 1).unwrap_or(self.tabs.len());
            self.tabs.insert(ix, tab);
        }
        self.active_tab_id = new_id;
        self.reveal_nav();
        self.snapshot_active_host_tabs();
        self.save_prefs();
        cx.emit(AppEvent::TabActiveChanged { tab_id: old_id, active: false });
        cx.emit(AppEvent::TabActiveChanged { tab_id: new_id, active: true });
        cx.emit(AppEvent::TabScreenChanged { tab_id: new_id, screen });
        cx.emit(AppEvent::TabsChanged);
        if has_proj {
            self.refresh_tab_counts(new_id, cx);
        } else {
            self.hydrate_restored_tabs_from_projects(cx);
        }
        cx.notify();
        Some(new_id)
    }
}
