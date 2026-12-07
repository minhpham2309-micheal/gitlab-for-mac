use std::future::Future;

use gpui_kit::{Context, Window};

use crate::gitlab::{
    AccessRequest, GitLab, Project, ProjectMember, ProjectPermissions, SharedGroup,
    ACCESS_DEVELOPER, ACCESS_GUEST,
};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::confirm::{open_guarded_destructive_confirm, DestructiveConfirm};
use super::super::super::pajamas::{
    components::{push_gl_toast, GlToast},
    patterns::DestructiveConfirmTier,
};
use super::super::super::state::ProjectInvalidation;
use super::members::MembersView;
use super::members_editor::format_mutation_error;
use super::members_model::{can_edit_direct_member, is_sole_direct_owner};

struct ConfirmSnapshot {
    host: String,
    project: Project,
    client: GitLab,
    h_ep: u64,
    p_ep: u64,
    me_id: Option<u64>,
    perms: ProjectPermissions,
}

impl MembersView {
    fn confirm_snapshot(&self, cx: &Context<Self>) -> Option<ConfirmSnapshot> {
        let r = self.state.read(cx);
        let tab = r.tab(self.tab_id)?;
        Some(ConfirmSnapshot {
            host: r.active_host.as_ref().map(|h| h.hostname.clone()).unwrap_or_default(),
            project: tab.project.clone()?,
            client: r.gitlab.clone()?,
            h_ep: r.host_epoch,
            p_ep: tab.project_epoch,
            me_id: r.current_user.as_ref().map(|u| u.id),
            perms: tab.project_permissions,
        })
    }

    fn spawn_member_reload<F>(
        &mut self, h_ep: u64, p_ep: u64, invalidate_pid: Option<u64>,
        fut: F, window: &mut Window, cx: &mut Context<Self>,
    ) where
        F: Future<Output = Result<(&'static str, bool), String>> + Send + 'static,
    {
        let tab_id = self.tab_id;
        self.mutation_task = Some(cx.spawn_in(window, async move |this, cx| {
            let res = spawn_tokio(fut).await;
            let _ = this.update_in(cx, |v, w, cx| {
                let (valid, active) = {
                    let cur = v.state.read(cx);
                    (cur.host_epoch == h_ep && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep), cur.active_tab_id == tab_id)
                };
                if !valid { return; }
                match res {
                    Ok(Ok((msg, is_info))) => {
                        if active { push_gl_toast(if is_info { GlToast::info(msg) } else { GlToast::success(msg) }, w, cx); }
                        if let Some(pid) = invalidate_pid {
                            v.state.update(cx, |s, cx| s.notify_project_changed(pid, ProjectInvalidation::AFTER_MEMBER_MUTATION, cx));
                        }
                        v.load_all(false, cx);
                    }
                    Ok(Err(err)) | Err(err) => if active { push_gl_toast(GlToast::danger(err), w, cx); },
                }
            });
        }));
    }

    fn open_member_confirm(
        &self, snap: &ConfirmSnapshot, req: DestructiveConfirm, require_manage: bool,
        on_confirm: impl Fn(&mut Window, &mut gpui_kit::App) + 'static, window: &mut Window, cx: &mut Context<Self>,
    ) {
        let (st_guard, tab_id, h_ep, p_ep) = (self.state.clone(), self.tab_id, snap.h_ep, snap.p_ep);
        open_guarded_destructive_confirm(req, DestructiveConfirmTier::Standard, move |cx| {
            let r = st_guard.read(cx);
            r.is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::Members)
                && r.tab(tab_id).is_some_and(|t| {
                    if require_manage { t.project_permissions.can_manage_members() }
                    else { t.project_permissions.can_leave_project() }
                })
        }, on_confirm, window, cx);
    }

    pub(super) fn confirm_remove_member(&mut self, member: ProjectMember, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snap) = self.confirm_snapshot(cx) else { return; };
        if !can_edit_direct_member(&member, &self.members, snap.perms.can_manage_members(), snap.perms.access_level, snap.me_id) { return; }
        let (weak, uid, h_ep, p_ep, pid, client) =
            (cx.entity().downgrade(), member.id, snap.h_ep, snap.p_ep, snap.project.id, snap.client.clone());
        let req = DestructiveConfirm {
            title: "Remove member".into(), action_label: "Remove member".into(), host: snap.host.clone(),
            project: snap.project.path_with_namespace.clone(), target: format!("{} (@{})", member.name, member.username),
            detail: "Remove this direct member from the project? Inherited group access is unaffected.".into(),
        };
        self.open_member_confirm(&snap, req, true, move |w, cx| {
            let c = client.clone();
            let _ = weak.update(cx, |v, cx| v.spawn_member_reload(h_ep, p_ep, Some(pid), async move {
                c.remove_project_member(pid, uid).await.map(|()| ("Member removed", false)).map_err(|e| format_mutation_error(&e))
            }, w, cx));
        }, window, cx);
    }

    pub(super) fn confirm_leave_project(&mut self, member: ProjectMember, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snap) = self.confirm_snapshot(cx) else { return; };
        if !snap.perms.can_leave_project() || !member.is_direct || is_sole_direct_owner(&member, &self.members) { return; }
        let (weak, tab_id, uid, h_ep, pid, client) =
            (cx.entity().downgrade(), self.tab_id, member.id, snap.h_ep, snap.project.id, snap.client.clone());
        let req = DestructiveConfirm {
            title: "Leave project".into(), action_label: "Leave project".into(), host: snap.host.clone(),
            project: snap.project.path_with_namespace.clone(), target: format!("@{}", member.username),
            detail: "You will lose your direct membership to this project.".into(),
        };
        self.open_member_confirm(&snap, req, false, move |w, cx| {
            let c = client.clone();
            let _ = weak.update(cx, |v, cx| {
                v.mutation_task = Some(cx.spawn_in(w, async move |this, cx| {
                    let res = spawn_tokio(async move { c.remove_project_member(pid, uid).await.map_err(|e| format_mutation_error(&e)) }).await;
                    let _ = this.update_in(cx, |v, w, cx| {
                        if v.state.read(cx).host_epoch != h_ep { return; }
                        match res {
                            Ok(Ok(())) => {
                                push_gl_toast(GlToast::info("Left project"), w, cx);
                                v.state.update(cx, |s, cx| s.finish_leave_project(tab_id, pid, cx));
                            }
                            Ok(Err(err)) | Err(err) => push_gl_toast(GlToast::danger(err), w, cx),
                        }
                    });
                }));
            });
        }, window, cx);
    }

    pub(super) fn confirm_unshare_group(&mut self, group: SharedGroup, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snap) = self.confirm_snapshot(cx) else { return; };
        if !snap.perms.can_manage_members() { return; }
        let (weak, gid, h_ep, p_ep, pid, client) =
            (cx.entity().downgrade(), group.group_id, snap.h_ep, snap.p_ep, snap.project.id, snap.client.clone());
        let req = DestructiveConfirm {
            title: "Remove shared group".into(), action_label: "Remove group".into(), host: snap.host.clone(),
            project: snap.project.path_with_namespace.clone(), target: group.group_full_path,
            detail: "Revoke this group's shared access to the project?".into(),
        };
        self.open_member_confirm(&snap, req, true, move |w, cx| {
            let c = client.clone();
            let _ = weak.update(cx, |v, cx| v.spawn_member_reload(h_ep, p_ep, Some(pid), async move {
                c.unshare_project_group(pid, gid).await.map(|()| ("Shared group removed", false)).map_err(|e| format_mutation_error(&e))
            }, w, cx));
        }, window, cx);
    }

    pub(super) fn approve_request(&mut self, req: AccessRequest, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snap) = self.confirm_snapshot(cx) else { return; };
        if !snap.perms.can_manage_members() { return; }
        let lvl = if req.access_level == 0 { ACCESS_DEVELOPER } else { req.access_level }
            .clamp(ACCESS_GUEST, snap.perms.access_level.max(ACCESS_GUEST));
        let (h_ep, p_ep, pid, client) = (snap.h_ep, snap.p_ep, snap.project.id, snap.client);
        self.spawn_member_reload(h_ep, p_ep, Some(pid), async move {
            client.approve_access_request(pid, req.id, lvl).await.map(|()| ("Access request approved", false)).map_err(|e| format_mutation_error(&e))
        }, window, cx);
    }

    pub(super) fn confirm_deny_request(&mut self, req_item: AccessRequest, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snap) = self.confirm_snapshot(cx) else { return; };
        if !snap.perms.can_manage_members() { return; }
        let (weak, uid, h_ep, p_ep, pid, client) =
            (cx.entity().downgrade(), req_item.id, snap.h_ep, snap.p_ep, snap.project.id, snap.client.clone());
        let req = DestructiveConfirm {
            title: "Deny access request".into(), action_label: "Deny request".into(), host: snap.host.clone(),
            project: snap.project.path_with_namespace.clone(), target: format!("{} (@{})", req_item.name, req_item.username),
            detail: "Deny this user's pending access request?".into(),
        };
        self.open_member_confirm(&snap, req, true, move |w, cx| {
            let c = client.clone();
            let _ = weak.update(cx, |v, cx| v.spawn_member_reload(h_ep, p_ep, None, async move {
                c.deny_access_request(pid, uid).await.map(|()| ("Access request denied", true)).map_err(|e| format_mutation_error(&e))
            }, w, cx));
        }, window, cx);
    }
}
