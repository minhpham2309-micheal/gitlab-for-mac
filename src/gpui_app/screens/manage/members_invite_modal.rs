use std::time::Duration;

use gpui_kit::{
    component::{input::{InputEvent, InputState}, WindowExt as _},
    AppContext as _, Context, Window,
};

use crate::gitlab::{assignable_roles_for, Group, SharedGroup, ACCESS_DEVELOPER, ACCESS_GUEST};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::pajamas::{
    components::{push_gl_toast, GlButtonVariant, GlModal, GlModalSize, GlModalVariant, GlToast},
    dropdowns::{GlListboxItem, GlListboxState},
    forms::GlDatepicker,
};
use super::super::super::state::ProjectInvalidation;
use super::members::MembersView;
use super::members_editor::format_mutation_error;
pub use super::members_invite_body::{InviteModalKind, InviteModalState};
use super::members_invite_body::render_invite_modal_body;

pub fn filter_shareable_groups(groups: Vec<Group>, project_path: &str, shared: &[SharedGroup]) -> Vec<Group> {
    let proj_lower = project_path.trim_matches('/').to_ascii_lowercase();
    groups.into_iter().filter(|g| {
        let gp = g.full_path.trim_matches('/').to_ascii_lowercase();
        let is_ancestor = !gp.is_empty() && (proj_lower == gp || proj_lower.starts_with(&format!("{gp}/")));
        !is_ancestor && !shared.iter().any(|s| s.group_id == g.id)
    }).collect()
}

impl MembersView {
    pub(super) fn clear_invite_modal(&mut self) {
        self.invite_modal_gen = self.invite_modal_gen.wrapping_add(1);
        self.invite_modal = None;
    }

    pub(super) fn open_invite_modal(&mut self, kind: InviteModalKind, window: &mut Window, cx: &mut Context<Self>) {
        let (host, project, perms, h_ep, p_ep) = {
            let st = self.state.read(cx);
            let Some(tab) = st.tab(self.tab_id) else { return; };
            let Some(project) = tab.project.clone() else { return; };
            (st.active_host.as_ref().map(|h| h.hostname.clone()).unwrap_or_default(), project, tab.project_permissions, st.host_epoch, tab.project_epoch)
        };
        if !perms.can_manage_members() { return; }
        self.invite_modal_gen = self.invite_modal_gen.wrapping_add(1);
        let modal_gen = self.invite_modal_gen;
        let ph = if kind == InviteModalKind::Member { "Search by name or @username…" } else { "Search groups you belong to…" };
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder(ph));
        let roles = assignable_roles_for(perms.access_level);
        let default_lvl = roles.iter().find(|(l, _)| *l == ACCESS_DEVELOPER).or_else(|| roles.first()).map(|(l, _)| *l).unwrap_or(ACCESS_GUEST);
        let role_items: Vec<GlListboxItem> = roles.into_iter().map(|(l, lbl)| GlListboxItem::new(l.to_string(), lbl)).collect();
        let role_state = cx.new(|_| { let mut s = GlListboxState::single(role_items); s.selected = vec![default_lvl.to_string().into()]; s });
        let date_state = GlDatepicker::new_state(window, cx);
        let sub = cx.subscribe_in(&search_input, window, move |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) { this.trigger_invite_search(modal_gen, cx); }
        });
        let sub_role = cx.observe(&role_state, |_, _, cx| cx.refresh_windows());
        self.invite_modal = Some(InviteModalState {
            kind, modal_gen, host, project_path: project.path_with_namespace, project_id: project.id,
            host_epoch: h_ep, project_epoch: p_ep, search_input, role_state, date_state,
            user_results: Vec::new(), selected_user: None, group_results: Vec::new(), selected_group: None,
            searching: false, submitting: false, error: None, search_task: None, submit_task: None, _subs: vec![sub, sub_role],
        });
        self.trigger_invite_search(modal_gen, cx);

        let (title, ok_label) = if kind == InviteModalKind::Member { ("Invite members", "Invite") } else { ("Invite a group", "Invite group") };
        let (ent_body, ent_dis, ent_load, ent_ok, ent_close) = (cx.entity().clone(), cx.entity().clone(), cx.entity().clone(), cx.entity().clone(), cx.entity().clone());
        GlModal::new(title).size(GlModalSize::Md).variant(GlModalVariant::Default).dismissible(true).cancel_label("Cancel")
            .body(move |w, cx| render_invite_modal_body(&ent_body, w, cx))
            .primary_action(ok_label, GlButtonVariant::Confirm, move |_, w, cx| { ent_ok.update(cx, |v, cx| v.submit_invite_modal(modal_gen, w, cx)); false })
            .primary_disabled_when(move |cx| {
                let Some(m) = ent_dis.read(cx).invite_modal.as_ref().filter(|m| m.modal_gen == modal_gen) else { return true; };
                m.submitting || if m.kind == InviteModalKind::Member { m.selected_user.is_none() } else { m.selected_group.is_none() }
            })
            .primary_loading_when(move |cx| ent_load.read(cx).invite_modal.as_ref().is_some_and(|m| m.modal_gen == modal_gen && m.submitting))
            .on_close(move |_, _, cx| ent_close.update(cx, |v, cx| {
                if v.invite_modal.as_ref().is_some_and(|m| m.modal_gen == modal_gen) { v.clear_invite_modal(); cx.notify(); }
            }))
            .open(window, cx);
    }

    pub(super) fn trigger_invite_search(&mut self, modal_gen: u64, cx: &mut Context<Self>) {
        let Some(m) = self.invite_modal.as_mut().filter(|m| m.modal_gen == modal_gen) else { return; };
        let st = self.state.read(cx);
        if st.offline_mode { return; }
        let Some(client) = st.gitlab.clone() else { return; };
        let (kind, q, h_ep, p_ep, proj_path, shared) = (
            m.kind, m.search_input.read(cx).value().trim().to_string(), m.host_epoch, m.project_epoch,
            m.project_path.clone(), self.shared_groups.clone(),
        );
        m.searching = true;
        cx.refresh_windows();
        m.search_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                tokio::time::sleep(Duration::from_millis(200)).await;
                match kind {
                    InviteModalKind::Member => client.search_users(&q).await.map(|u| (u, Vec::new())).map_err(|e| e.api_message()),
                    InviteModalKind::Group => client.search_shareable_groups(&q).await
                        .map(|g| (Vec::new(), filter_shareable_groups(g, &proj_path, &shared))).map_err(|e| e.api_message()),
                }
            }).await;
            let _ = this.update(cx, |v, cx| {
                if !v.state.read(cx).is_confirm_context_valid(h_ep, v.tab_id, p_ep, Screen::Members) { return; }
                let Some(m) = v.invite_modal.as_mut().filter(|m| m.modal_gen == modal_gen) else { return; };
                m.searching = false;
                match res {
                    Ok(Ok((u, g))) => if kind == InviteModalKind::Member { m.user_results = u; } else { m.group_results = g; },
                    Ok(Err(err)) | Err(err) => m.error = Some(err),
                }
                cx.refresh_windows();
            });
        }));
    }

    fn submit_invite_modal(&mut self, modal_gen: u64, window: &mut Window, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let Some(m) = self.invite_modal.as_mut().filter(|m| m.modal_gen == modal_gen) else { return; };
        if m.submitting { return; }
        let (h_ep, p_ep, pid, kind) = (m.host_epoch, m.project_epoch, m.project_id, m.kind);
        let role: u32 = m.role_state.read(cx).selected.first().and_then(|s| s.parse().ok()).unwrap_or(ACCESS_GUEST);
        let exp = m.date_state.read(cx).date_time().format("%Y-%m-%d").map(|s| s.to_string());
        let (sel_user, sel_group) = (m.selected_user.as_ref().map(|u| u.id), m.selected_group.as_ref().map(|g| g.id));
        let (client, ok_ctx) = {
            let r = self.state.read(cx);
            let ok = r.is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::Members)
                && r.tab(tab_id).is_some_and(|t| t.project_permissions.can_manage_members() && role <= t.project_permissions.access_level);
            (r.gitlab.clone(), ok)
        };
        if !ok_ctx { self.clear_invite_modal(); window.close_all_dialogs(cx); return; }
        let Some(client) = client else { return; };
        (m.submitting, m.error) = (true, None);
        cx.refresh_windows();
        m.submit_task = Some(cx.spawn_in(window, async move |this, cx| {
            let res = spawn_tokio(async move {
                match kind {
                    InviteModalKind::Member => client.add_project_member(pid, sel_user.ok_or("Select a user first")?, role, exp.as_deref()).await.map(|_| ()).map_err(|e| format_mutation_error(&e)),
                    InviteModalKind::Group => client.share_project_with_group(pid, sel_group.ok_or("Select a group first")?, role, exp.as_deref()).await.map_err(|e| format_mutation_error(&e)),
                }
            }).await;
            let _ = this.update_in(cx, |v, w, cx| {
                let valid = {
                    let st = v.state.read(cx);
                    st.is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::Members)
                        && st.tab(tab_id).is_some_and(|t| t.project_permissions.can_manage_members())
                };
                if !valid || v.invite_modal.as_ref().is_none_or(|m| m.modal_gen != modal_gen) { return; }
                match res {
                    Ok(Ok(())) => {
                        v.clear_invite_modal(); w.close_dialog(cx);
                        push_gl_toast(GlToast::success(if kind == InviteModalKind::Member { "Member invited" } else { "Group invited" }), w, cx);
                        v.state.update(cx, |s, cx| s.notify_project_changed(pid, ProjectInvalidation::AFTER_MEMBER_MUTATION, cx));
                        v.load_all(false, cx);
                    }
                    Ok(Err(err)) | Err(err) => {
                        if let Some(m) = v.invite_modal.as_mut().filter(|m| m.modal_gen == modal_gen) { m.submitting = false; m.error = Some(err); }
                        cx.refresh_windows();
                    }
                }
            });
        }));
    }
}
