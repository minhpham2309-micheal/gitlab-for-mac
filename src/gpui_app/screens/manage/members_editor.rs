use gpui_kit::{
    component::{
        calendar::Date,
        date_picker::{DatePickerEvent, DatePickerState},
    },
    AppContext as _, Context, Entity, Subscription, Task, Window,
};

use crate::gitlab::{assignable_roles_for, GitLabError, ProjectMember, ProjectPermissions};
use crate::runtime::spawn_tokio;

use super::super::super::pajamas::{
    components::{push_gl_toast, GlToast},
    dropdowns::{GlListboxItem, GlListboxState},
    forms::GlDatepicker,
};
use super::super::super::state::ProjectInvalidation;
use super::members::MembersView;
use super::members_model::can_edit_direct_member;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberEditField {
    Role,
    Expiration,
}

pub struct ActiveMemberEditor {
    pub member_id: u64,
    pub field: MemberEditField,
    pub role_state: Option<Entity<GlListboxState>>,
    pub date_state: Option<Entity<DatePickerState>>,
    pub syncing_editor: bool,
    pub saving: bool,
    pub mutation_seq: u64,
    pub mutation_task: Option<Task<()>>,
    pub _sub: Option<Subscription>,
}

pub fn format_mutation_error(err: &GitLabError) -> String {
    match err {
        GitLabError::Http { status: 403, .. } => {
            "Insufficient token scope or permissions (requires api scope & Maintainer+)".into()
        }
        _ => err.api_message(),
    }
}

pub fn parse_picker_date(raw: Option<&str>) -> Date {
    Date::Single(raw.and_then(|s| s.trim().parse().ok()))
}

impl MembersView {
    pub(super) fn clear_active_editor(&mut self) {
        self.active_editor = None;
    }

    fn editable_permissions(&self, member: &ProjectMember, cx: &Context<Self>) -> Option<ProjectPermissions> {
        let (perms, me_id) = {
            let st = self.state.read(cx);
            (
                st.tab(self.tab_id).map(|t| t.project_permissions).unwrap_or_default(),
                st.current_user.as_ref().map(|u| u.id),
            )
        };
        can_edit_direct_member(member, &self.members, perms.can_manage_members(), perms.access_level, me_id)
            .then_some(perms)
    }

    pub fn open_role_editor(&mut self, member: &ProjectMember, cx: &mut Context<Self>) {
        let Some(perms) = self.editable_permissions(member, cx) else { return; };
        let cur_level = member.direct_access_level.unwrap_or(member.effective_access_level);
        let items: Vec<GlListboxItem> = assignable_roles_for(perms.access_level)
            .into_iter()
            .map(|(lvl, lbl)| GlListboxItem::new(lvl.to_string(), lbl))
            .collect();
        let role_state = cx.new(|_| {
            let mut st = GlListboxState::single(items);
            st.selected = vec![cur_level.to_string().into()];
            st.open = true;
            st
        });
        let sub = cx.observe(&role_state, |this, rs, cx| {
            if !rs.read(cx).open && this.active_editor.as_ref().is_some_and(|e| !e.saving) {
                this.active_editor = None;
            }
            cx.notify();
        });
        self.active_editor = Some(ActiveMemberEditor {
            member_id: member.id, field: MemberEditField::Role, role_state: Some(role_state),
            date_state: None, syncing_editor: false, saving: false, mutation_seq: 0,
            mutation_task: None, _sub: Some(sub),
        });
        cx.notify();
    }

    pub fn open_expiration_editor(&mut self, member: &ProjectMember, window: &mut Window, cx: &mut Context<Self>) {
        if self.editable_permissions(member, cx).is_none() { return; }
        let date_state = GlDatepicker::new_state(window, cx);
        let init_date = parse_picker_date(member.expires_at.as_deref());
        // Hydrate date_state BEFORE subscribing so opening never triggers a spurious PUT.
        date_state.update(cx, |s, cx| s.set_date(init_date, window, cx));
        let member_id = member.id;
        let sub = cx.subscribe_in(&date_state, window, move |this, _, ev: &DatePickerEvent, w, cx| {
            let DatePickerEvent::Change(dt) = ev;
            let Some(ed) = this.active_editor.as_mut().filter(|e| e.member_id == member_id) else { return; };
            if ed.syncing_editor { ed.syncing_editor = false; return; }
            if ed.saving { return; }
            let next_exp = dt.format("%Y-%m-%d").map(|s| s.to_string());
            let Some(m) = this.members.iter().find(|m| m.id == member_id) else { return; };
            if next_exp == m.expires_at { return; }
            let level = m.direct_access_level.unwrap_or(m.effective_access_level);
            this.submit_member_update(member_id, level, Some(next_exp), w, cx);
        });
        self.active_editor = Some(ActiveMemberEditor {
            member_id, field: MemberEditField::Expiration, role_state: None,
            date_state: Some(date_state), syncing_editor: false, saving: false,
            mutation_seq: 0, mutation_task: None, _sub: Some(sub),
        });
        cx.notify();
    }

    pub(super) fn submit_member_update(
        &mut self, user_id: u64, access_level: u32, expires_at: Option<Option<String>>,
        window: &mut Window, cx: &mut Context<Self>,
    ) {
        let tab_id = self.tab_id;
        let (client, project, h_ep, p_ep, can_manage) = {
            let st = self.state.read(cx);
            let Some(tab) = st.tab(tab_id) else { return; };
            (st.gitlab.clone(), tab.project.clone(), st.host_epoch, tab.project_epoch, tab.project_permissions.can_manage_members())
        };
        if !can_manage { return; }
        let (Some(client), Some(project)) = (client, project) else { return; };
        let prev_exp = self.members.iter().find(|m| m.id == user_id).and_then(|m| m.expires_at.clone());
        let exp_payload = expires_at.unwrap_or_else(|| prev_exp.clone());
        let Some(ed) = &mut self.active_editor else { return; };
        if ed.member_id != user_id || ed.saving { return; }
        ed.saving = true;
        ed.mutation_seq = ed.mutation_seq.wrapping_add(1);
        let seq = ed.mutation_seq;
        cx.notify();
        let task = cx.spawn_in(window, async move |this, cx| {
            let res = spawn_tokio(async move {
                client.update_project_member(project.id, user_id, access_level, Some(exp_payload.as_deref()))
                    .await.map_err(|e| format_mutation_error(&e))
            }).await;
            let _ = this.update_in(cx, |v, w, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                let stale = v.active_editor.as_ref().is_none_or(|e| e.member_id != user_id || e.mutation_seq != seq);
                if stale { return; }
                match res {
                    Ok(Ok(_)) => {
                        v.active_editor = None;
                        push_gl_toast(GlToast::success("Member updated"), w, cx);
                        v.state.update(cx, |s, cx| s.notify_project_changed(project.id, ProjectInvalidation::AFTER_MEMBER_MUTATION, cx));
                        v.load_all(false, cx);
                    }
                    Ok(Err(err)) | Err(err) => {
                        if let Some(ed) = &mut v.active_editor {
                            ed.saving = false;
                            if let Some(ds) = ed.date_state.clone() {
                                ed.syncing_editor = true;
                                ds.update(cx, |s, cx| s.set_date(parse_picker_date(prev_exp.as_deref()), w, cx));
                                cx.defer_in(w, move |this, _, _| {
                                    if let Some(e) = &mut this.active_editor && e.member_id == user_id {
                                        e.syncing_editor = false;
                                    }
                                });
                            }
                        }
                        push_gl_toast(GlToast::danger(err), w, cx);
                    }
                }
                cx.notify();
            });
        });
        if let Some(ed) = &mut self.active_editor { ed.mutation_task = Some(task); }
    }
}
