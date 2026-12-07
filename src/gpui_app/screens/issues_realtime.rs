use std::collections::HashSet;
use std::time::{Duration, Instant};

use gpui_kit::Context;
use tokio::sync::broadcast::error::RecvError;

use crate::gitlab::realtime::{CapabilityKind, RealtimeEvent, RealtimeTopic};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::state::{ProjectInvalidation, SWR_REVALIDATE_AGE};
use super::issues::IssuesView;

const RT_DEBOUNCE_MS: u64 = 350;
const RECONNECT_RESYNC_COOLDOWN: Duration = Duration::from_secs(2);
const ISS_DIRTY_LIST: u8 = 1 << 0;
const ISS_DIRTY_DETAIL: u8 = 1 << 1;
const ISS_DIRTY_NOTES: u8 = 1 << 2;

impl IssuesView {
    pub fn active_realtime_lease_count(&self) -> usize { self.rt_leases.len() }

    pub(crate) fn stop_issues_realtime(&mut self) {
        self.rt_leases.clear();
        (self.rt_task, self.rt_debounce_task, self.rt_dirty_flags) = (None, None, 0);
    }

    pub(crate) fn sync_issues_realtime(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let (active, project_id, has_hub, supports_ns) = {
            let st = self.state.read(cx);
            (
                st.is_tab_screen_active(tab_id, Screen::Issues),
                st.tab(tab_id).and_then(|t| t.project.as_ref().map(|p| p.id)),
                st.realtime.is_some(),
                st.realtime.as_ref().is_some_and(|h| h.capability_supported(CapabilityKind::NamespaceWorkItemChanges)),
            )
        };
        if !active || project_id.is_none() || !has_hub {
            self.stop_issues_realtime();
            return;
        }
        let project_id = project_id.unwrap();
        if supports_ns && self.namespace_gid.is_none() && self.ns_task.is_none() && !self.ns_attempted {
            self.load_namespace_gid(cx);
        }
        let mut desired = HashSet::new();
        if supports_ns && let Some(ns_gid) = self.namespace_gid.clone() {
            desired.insert(RealtimeTopic::NamespaceWorkItemChanges { namespace_gid: ns_gid });
        }
        if let Some(issue) = &self.selected {
            desired.insert(RealtimeTopic::NoteableNotes { project_id, noteable_type: "issue", noteable_id: issue.id });
            desired.insert(RealtimeTopic::WorkItemUpdated { work_item_id: issue.id });
            desired.insert(RealtimeTopic::IssuableTodo { issuable_type: "issue", issuable_id: issue.id });
        }
        if desired.is_empty() {
            self.stop_issues_realtime();
            return;
        }
        self.ensure_issues_rt_listener(cx);
        if let Some(hub) = self.state.read(cx).realtime.as_ref() {
            for topic in &desired {
                if !self.rt_leases.contains_key(topic) {
                    self.rt_leases.insert(topic.clone(), hub.subscribe(topic.clone()));
                }
            }
        }
        self.rt_leases.retain(|topic, _| desired.contains(topic));
    }

    fn load_namespace_gid(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.ns_attempted = true;
        self.ns_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move { client.project_namespace_gid(&project.path_with_namespace).await }).await;
            let _ = this.update(cx, |v, cx| {
                v.ns_task = None;
                let cur = v.state.read(cx);
                if cur.host_epoch == h_ep && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep) && let Ok(Some(ns)) = res {
                    v.namespace_gid = Some(ns);
                    v.sync_issues_realtime(cx);
                }
            });
        }));
    }

    fn ensure_issues_rt_listener(&mut self, cx: &mut Context<Self>) {
        if self.rt_task.is_some() { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let (Some(hub), Some(tab)) = (st.realtime.as_ref(), st.tab(tab_id)) else { return; };
        let Some(project_id) = tab.project.as_ref().map(|p| p.id) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let mut rx = hub.events();
        self.rt_task = Some(cx.spawn(async move |this, cx| loop {
            match rx.recv().await {
                Ok(ev) => if !matches!(this.update(cx, |v, cx| v.handle_issues_rt_event(ev, h_ep, p_ep, project_id, cx)), Ok(true)) { break; },
                Err(RecvError::Lagged(_)) => if !matches!(this.update(cx, |v, cx| v.handle_issues_rt_lagged(h_ep, p_ep, cx)), Ok(true)) { break; },
                Err(RecvError::Closed) => { let _ = this.update(cx, |v, _| v.rt_task = None); break; }
            }
        }));
    }

    fn is_issues_rt_ctx_valid(&self, h_ep: u64, p_ep: u64, cx: &Context<Self>) -> bool {
        let cur = self.state.read(cx);
        cur.host_epoch == h_ep && cur.is_tab_screen_active(self.tab_id, Screen::Issues) && cur.tab(self.tab_id).is_some_and(|t| t.project_epoch == p_ep)
    }

    fn handle_issues_rt_lagged(&mut self, h_ep: u64, p_ep: u64, cx: &mut Context<Self>) -> bool {
        if !self.is_issues_rt_ctx_valid(h_ep, p_ep, cx) { self.rt_task = None; return false; }
        self.schedule_issues_refresh(ISS_DIRTY_LIST | ISS_DIRTY_DETAIL | ISS_DIRTY_NOTES, cx);
        self.sync_issues_realtime(cx);
        true
    }

    fn handle_issues_rt_event(
        &mut self, ev: RealtimeEvent, h_ep: u64, p_ep: u64, project_id: u64, cx: &mut Context<Self>,
    ) -> bool {
        if ev.host_epoch() != h_ep || !self.is_issues_rt_ctx_valid(h_ep, p_ep, cx) { self.rt_task = None; return false; }
        let sel_id = self.selected.as_ref().map(|i| i.id);
        match ev {
            RealtimeEvent::NoteableNotesUpdated { project_id: ev_pid, noteable_id, .. }
                if ev_pid == project_id && sel_id == Some(noteable_id) => self.schedule_issues_refresh(ISS_DIRTY_NOTES, cx),
            RealtimeEvent::WorkItemUpdated { work_item_id, .. } if sel_id == Some(work_item_id) => {
                self.schedule_issues_refresh(ISS_DIRTY_DETAIL | ISS_DIRTY_LIST, cx);
            }
            RealtimeEvent::IssuableTodoUpdated { issuable_id, .. } if sel_id == Some(issuable_id) => {
                self.state.update(cx, |s, cx| s.notify_todos_changed(cx));
            }
            RealtimeEvent::NamespaceWorkItemChanged { namespace_gid, .. }
                if self.namespace_gid.as_deref() == Some(namespace_gid.as_str()) =>
            {
                self.schedule_issues_refresh(ISS_DIRTY_LIST | if self.selected.is_some() { ISS_DIRTY_DETAIL } else { 0 }, cx);
            }
            RealtimeEvent::Reconnected { .. } => {
                let now = Instant::now();
                let ready = self.rt_last_resync.is_none_or(|t| now.saturating_duration_since(t) >= RECONNECT_RESYNC_COOLDOWN);
                self.sync_issues_realtime(cx);
                if ready {
                    self.rt_last_resync = Some(now);
                    self.schedule_issues_refresh(ISS_DIRTY_LIST | if self.selected.is_some() { ISS_DIRTY_DETAIL | ISS_DIRTY_NOTES } else { 0 }, cx);
                }
            }
            RealtimeEvent::TopicStateChanged { .. } | RealtimeEvent::TransportStateChanged { .. } | RealtimeEvent::CapabilityChanged { .. } => self.sync_issues_realtime(cx),
            _ => {}
        }
        true
    }

    fn schedule_issues_refresh(&mut self, flags: u8, cx: &mut Context<Self>) {
        self.rt_dirty_flags |= flags;
        if self.rt_debounce_task.is_some() { return; }
        self.rt_debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(RT_DEBOUNCE_MS)).await;
            let _ = this.update(cx, |v, cx| {
                v.rt_debounce_task = None;
                let dirty = v.rt_dirty_flags;
                v.rt_dirty_flags = 0;
                if dirty & ISS_DIRTY_LIST != 0 {
                    let tab_id = v.tab_id;
                    v.load_list(cx);
                    v.state.update(cx, |s, cx| s.refresh_tab_counts(tab_id, cx));
                }
                v.refresh_selected_silent(dirty & ISS_DIRTY_DETAIL != 0, dirty & ISS_DIRTY_NOTES != 0, cx);
            });
        }));
    }

    pub(crate) fn refresh_selected_silent(&mut self, need_detail: bool, need_notes: bool, cx: &mut Context<Self>) {
        if !need_detail && !need_notes { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode || !st.is_tab_screen_active(tab_id, Screen::Issues) { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project), Some(issue)) = (st.gitlab.clone(), tab.project.clone(), self.selected.clone()) else { return; };
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, issue.iid);
        self.detail_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                let d_fut = async { if need_detail { client.issue_detail(project.id, iid).await.ok() } else { None } };
                let n_fut = async { if need_notes { client.issue_notes(project.id, iid).await.ok() } else { None } };
                tokio::join!(d_fut, n_fut)
            }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                if v.selected.as_ref().is_some_and(|i| i.iid == iid) && let Ok((fresh_issue, fresh_notes)) = res {
                    if let Some(fresh) = fresh_issue {
                        if let Some(row) = v.issues.iter_mut().find(|i| i.iid == iid) { *row = fresh.clone(); }
                        v.selected = Some(fresh);
                    }
                    if let Some(notes) = fresh_notes { v.notes = notes; }
                    cx.notify();
                }
            });
        }));
    }

    pub(crate) fn on_issues_invalidated(&mut self, scope: ProjectInvalidation, cx: &mut Context<Self>) {
        if !scope.issues { return; }
        self.dirty = true;
        if self.state.read(cx).is_tab_screen_active(self.tab_id, Screen::Issues) { self.maybe_revalidate_on_activate(cx); }
    }

    pub(crate) fn maybe_revalidate_on_activate(&mut self, cx: &mut Context<Self>) {
        self.sync_issues_realtime(cx);
        if self.list_task.is_some() { return; }
        if self.issues.is_empty() { self.dirty = false; self.load_list(cx); return; }
        let stale = self.last_loaded_at.is_none_or(|t| t.elapsed() >= SWR_REVALIDATE_AGE);
        if self.dirty || stale {
            self.dirty = false;
            self.load_list(cx);
            if self.selected.is_some() { self.refresh_selected_silent(true, true, cx); }
        }
    }

    pub(crate) fn fetch_issue_detail_fallback(&mut self, iid: u64, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.detail_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                client.issue_detail(project.id, iid).await.map_err(|e| e.to_string())
            }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                match res {
                    Ok(Ok(issue)) => v.select_issue(issue, cx),
                    Ok(Err(err)) | Err(err) => v.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
            });
        }));
    }
}
