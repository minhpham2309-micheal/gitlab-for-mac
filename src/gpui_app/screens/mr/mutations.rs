use gpui_kit::{Context, Window};
use serde_json::json;

use crate::gitlab::{mr_can_review, GitLabError, MergeRequest};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::confirm::{open_destructive_confirm, DestructiveConfirm};
use super::super::super::state::ProjectInvalidation;
use super::MergeRequestsView;

impl MergeRequestsView {
    fn mutation_allowed(&self, kind: &str, mr: &MergeRequest, cx: &gpui_kit::App) -> bool {
        let p = self.mr_permissions(mr, cx);
        match kind {
            "merge" | "auto_merge" => p.can_merge,
            "approve" => p.can_approve,
            "unapprove" => p.can_unapprove,
            "rebase" => p.can_rebase,
            "reopen" => p.can_reopen,
            _ => p.can_close,
        }
    }

    pub fn perform_mr_mutation(
        &mut self,
        kind: &'static str,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(mr), Some(project)) = (self.selected.clone(), tab.project.clone()) else { return; };
        if !self.mutation_allowed(kind, &mr, cx) { return; }
        if kind != "reopen" && !mr_can_review(&mr.state) {
            self.state.update(cx, |s, cx| s.set_tab_status(tab_id, "Only open merge requests can be mutated", cx));
            return;
        }
        if matches!(kind, "merge" | "close") && let Some(window) = window {
            let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, mr.iid);
            let host = st.active_host.as_ref().map(|h| h.hostname.clone()).unwrap_or_default();
            let weak = cx.entity().downgrade();
            open_destructive_confirm(
                DestructiveConfirm {
                    title: if kind == "merge" { "Merge merge request".into() } else { "Close merge request".into() },
                    action_label: if kind == "merge" { "Merge".into() } else { "Close MR".into() },
                    host, project: project.path_with_namespace.clone(),
                    target: format!("!{} {}", mr.iid, mr.title),
                    detail: format!("Confirm {kind} on !{}?", mr.iid),
                },
                move |_, cx| {
                    let _ = weak.update(cx, |v, cx| {
                        let cur = v.state.read(cx);
                        if cur.is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::MergeRequests)
                            && v.selected.as_ref().map(|m| m.iid) == Some(iid)
                        {
                            v.exec_mr_mutation(kind, cx);
                        }
                    });
                },
                window, cx,
            );
            return;
        }
        self.exec_mr_mutation(kind, cx);
    }

    pub(crate) fn exec_mr_mutation(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(mr), Some(client), Some(project)) = (self.selected.clone(), st.gitlab.clone(), tab.project.clone()) else { return; };
        if !self.mutation_allowed(kind, &mr, cx) { return; }
        if kind != "reopen" && !mr_can_review(&mr.state) {
            self.state.update(cx, |s, cx| s.set_tab_status(tab_id, "Only open merge requests can be mutated", cx));
            return;
        }
        let (h_ep, p_ep, remove_br, squash) = (st.host_epoch, tab.project_epoch, self.remove_source_branch, self.squash_commits);
        let custom_msg = self.edit_commit_msg.then(|| self.commit_msg_input.read(cx).value().to_string());
        let mr_clone = mr.clone();
        self.detail_refresh_gen = self.detail_refresh_gen.wrapping_add(1);
        self.mutation_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                match kind {
                    "approve" => client.approve_mr(project.id, mr.iid).await.map(|_| "MR approved".to_string()),
                    "unapprove" => client.unapprove_mr(project.id, mr.iid).await.map(|_| "Approval revoked".to_string()),
                    "merge" => client.merge_mr_with_options(project.id, mr.iid, remove_br, squash, false, custom_msg.as_deref()).await.map(|_| "MR merged".to_string()),
                    "auto_merge" => client.merge_mr_with_options(project.id, mr.iid, remove_br, squash, true, custom_msg.as_deref()).await.map(|_| "Auto-merge enabled".to_string()),
                    "rebase" => client.rebase_mr(project.id, mr.iid).await.map(|_| "Rebase started".to_string()),
                    "reopen" => client.reopen_mr(project.id, mr.iid).await.map(|_| "MR reopened".to_string()),
                    _ => client.close_mr(project.id, mr.iid).await.map(|_| "MR closed".to_string()),
                }
            }).await;
            let _ = this.update(cx, |view, cx| {
                let cur = view.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                match res {
                    Ok(Ok(msg)) => {
                        let scope = match kind { "merge" => ProjectInvalidation::AFTER_MR_MERGE, "auto_merge" | "rebase" => ProjectInvalidation::AFTER_MR_REBASE, _ => ProjectInvalidation::AFTER_MR_MUTATION };
                        view.state.update(cx, |s, cx| { s.set_tab_status(tab_id, msg, cx); s.notify_project_changed(project.id, scope, cx); });
                        view.select_mr(mr_clone, false, cx);
                    }
                    Ok(Err(GitLabError::Http { status: 403 | 404, .. })) if matches!(kind, "approve" | "unapprove") => {
                        view.state.update(cx, |s, cx| s.set_tab_status(tab_id, "MR approvals unavailable on this GitLab instance", cx));
                    }
                    Ok(Err(err)) => view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err.to_string(), cx)),
                    Err(err) => view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
            });
        }));
    }

    pub fn add_mr_todo(&mut self, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(mr), Some(client), Some(project)) = (self.selected.clone(), st.gitlab.clone(), tab.project.clone()) else { return; };
        if !self.mr_permissions(&mr, cx).can_todo { return; }
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, mr.iid);
        self.mutation_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move { client.create_mr_todo(project.id, iid).await.map_err(|e| e.to_string()) }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                match res {
                    Ok(Ok(())) => {
                        v.todo_added = true;
                        v.state.update(cx, |s, cx| { s.set_tab_status(tab_id, "Added a to-do item", cx); s.notify_project_changed(project.id, ProjectInvalidation::AFTER_TODO_MUTATION, cx); });
                        cx.notify();
                    }
                    Ok(Err(e)) | Err(e) => v.state.update(cx, |s, cx| s.set_tab_status(tab_id, e, cx)),
                }
            });
        }));
    }

    pub fn toggle_award_emoji(&mut self, name: &'static str, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(mr), Some(client), Some(project)) = (self.selected.clone(), st.gitlab.clone(), tab.project.clone()) else { return; };
        if !self.mr_permissions(&mr, cx).can_comment { return; }
        let me = st.current_user.as_ref().map(|u| u.id);
        let existing_id = me.and_then(|uid| {
            self.award_emojis.iter().find(|a| a.name == name && a.user.as_ref().is_some_and(|u| u.id == uid)).map(|a| a.id)
        });
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, mr.iid);
        self.mutation_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                if let Some(aid) = existing_id {
                    client.delete_mr_award_emoji(project.id, iid, aid).await.map(|_| (Some(aid), None)).map_err(|e| e.to_string())
                } else {
                    client.add_mr_award_emoji(project.id, iid, name).await.map(|a| (None, Some(a))).map_err(|e| e.to_string())
                }
            }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || v.selected.as_ref().map(|m| m.iid) != Some(iid) { return; }
                match res {
                    Ok(Ok((Some(removed), None))) => { v.award_emojis.retain(|a| a.id != removed); v.overview_list.remeasure_items(0..1); }
                    Ok(Ok((None, Some(added)))) => { v.award_emojis.push(added); v.overview_list.remeasure_items(0..1); }
                    Ok(Err(e)) | Err(e) => v.state.update(cx, |s, cx| s.set_tab_status(tab_id, e, cx)),
                    _ => {}
                }
                cx.notify();
            });
        }));
    }

    pub fn assign_self(&mut self, as_reviewer: bool, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(mr), Some(client), Some(project), Some(me)) =
            (self.selected.clone(), st.gitlab.clone(), tab.project.clone(), st.current_user.clone())
        else {
            self.state.update(cx, |s, cx| s.set_tab_status(tab_id, "Current user unknown; sign in first", cx));
            return;
        };
        if !self.mr_permissions(&mr, cx).can_edit_metadata { return; }
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, mr.iid);
        let body = if as_reviewer {
            let mut ids: Vec<u64> = mr.reviewers.iter().map(|u| u.id).collect();
            if !ids.contains(&me.id) { ids.push(me.id); }
            json!({ "reviewer_ids": ids })
        } else {
            let mut ids: Vec<u64> = mr.assignees.iter().map(|u| u.id).collect();
            if !ids.contains(&me.id) { ids.push(me.id); }
            json!({ "assignee_ids": ids })
        };
        self.detail_refresh_gen = self.detail_refresh_gen.wrapping_add(1);
        self.mutation_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move { client.update_mr_fields(project.id, iid, body).await.map_err(|e| e.to_string()) }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || v.selected.as_ref().map(|m| m.iid) != Some(iid) { return; }
                match res {
                    Ok(Ok(updated)) => {
                        v.selected = Some(updated); v.sync_summary(cx);
                        v.state.update(cx, |s, cx| s.notify_project_changed(project.id, ProjectInvalidation::AFTER_MR_MUTATION, cx));
                        cx.notify();
                    }
                    Ok(Err(e)) | Err(e) => v.state.update(cx, |s, cx| s.set_tab_status(tab_id, e, cx)),
                }
            });
        }));
    }

    pub fn save_mr_edit(&mut self, title: String, description: String, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(mr), Some(client), Some(project)) = (self.selected.clone(), st.gitlab.clone(), tab.project.clone()) else { return; };
        if !self.mr_permissions(&mr, cx).can_edit { return; }
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, mr.iid);
        let body = json!({ "title": title, "description": description });
        self.detail_refresh_gen = self.detail_refresh_gen.wrapping_add(1);
        self.mutation_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move { client.update_mr_fields(project.id, iid, body).await.map_err(|e| e.to_string()) }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || v.selected.as_ref().map(|m| m.iid) != Some(iid) { return; }
                match res {
                    Ok(Ok(updated)) => {
                        v.selected = Some(updated); v.overview_list.remeasure_items(0..1); v.sync_summary(cx);
                        v.state.update(cx, |s, cx| { s.set_tab_status(tab_id, "Merge request updated", cx); s.notify_project_changed(project.id, ProjectInvalidation::AFTER_MR_MUTATION, cx); });
                        cx.notify();
                    }
                    Ok(Err(e)) | Err(e) => v.state.update(cx, |s, cx| s.set_tab_status(tab_id, e, cx)),
                }
            });
        }));
    }
}
