use gpui_kit::{Context, Window};

use crate::gitlab::{
    CreateLabelInput, GitLab, Project, ProjectLabel, ProjectPermissions, UpdateLabelInput,
};
use crate::runtime::spawn_tokio;

use super::super::super::pajamas::components::{push_gl_toast, GlToast};
use super::super::super::state::ProjectInvalidation;
use super::labels::LabelsView;
use super::labels_model::normalize_label_hex;
use super::members_editor::format_mutation_error;

pub(super) struct LabelCtx {
    pub(super) host: String,
    pub(super) project: Project,
    pub(super) client: GitLab,
    pub(super) h_ep: u64,
    pub(super) p_ep: u64,
    pub(super) perms: ProjectPermissions,
}

impl LabelsView {
    pub(super) fn label_ctx(&self, cx: &Context<Self>) -> Option<LabelCtx> {
        let r = self.state.read(cx);
        let tab = r.tab(self.tab_id)?;
        Some(LabelCtx {
            host: r.active_host.as_ref().map(|h| h.hostname.clone()).unwrap_or_default(),
            project: tab.project.clone()?,
            client: r.gitlab.clone()?,
            h_ep: r.host_epoch,
            p_ep: tab.project_epoch,
            perms: tab.project_permissions,
        })
    }

    pub(super) fn submit_label_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ctx) = self.label_ctx(cx) else { return; };
        if !ctx.perms.can_manage_labels() { return; }
        let Some(form) = self.form.as_mut() else { return; };
        if form.submitting { return; }
        let name = form.title_input.read(cx).value().trim().to_string();
        let desc = form.desc_input.read(cx).value().trim().to_string();
        let Some(color) = normalize_label_hex(form.color_input.read(cx).value().as_ref()) else {
            form.error = Some("Background color must be a valid hex value (#RGB or #RRGGBB).".into());
            cx.notify();
            return;
        };
        if name.is_empty() {
            form.error = Some("Title is required.".into());
            cx.notify();
            return;
        }
        let editing_id = form.editing_id;
        (form.submitting, form.error) = (true, None);
        cx.notify();
        let (tab_id, h_ep, p_ep, pid, client) =
            (self.tab_id, ctx.h_ep, ctx.p_ep, ctx.project.id, ctx.client);
        self.mutation_task = Some(cx.spawn_in(window, async move |this, cx| {
            let res = spawn_tokio(async move {
                match editing_id {
                    Some(lid) => client.update_label(pid, lid, &UpdateLabelInput {
                        new_name: Some(name), color: Some(color), description: Some(desc), ..Default::default()
                    }).await.map(|_| "Label updated").map_err(|e| format_mutation_error(&e)),
                    None => client.create_label(pid, &CreateLabelInput {
                        name, color, description: (!desc.is_empty()).then_some(desc), priority: None,
                    }).await.map(|_| "Label created").map_err(|e| format_mutation_error(&e)),
                }
            }).await;
            let _ = this.update_in(cx, |v, w, cx| {
                let (valid, active) = {
                    let cur = v.state.read(cx);
                    (cur.host_epoch == h_ep && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep), cur.active_tab_id == tab_id)
                };
                if !valid { return; }
                match res {
                    Ok(Ok(msg)) => {
                        v.close_label_form(cx);
                        if active { push_gl_toast(GlToast::success(msg), w, cx); }
                        v.state.update(cx, |s, cx| s.notify_project_changed(pid, ProjectInvalidation::AFTER_LABEL_MUTATION, cx));
                        v.load_labels(cx);
                    }
                    Ok(Err(err)) | Err(err) => {
                        if let Some(f) = &mut v.form { f.submitting = false; f.error = Some(err); }
                        cx.notify();
                    }
                }
            });
        }));
    }

    pub(super) fn toggle_subscribe(&mut self, label: ProjectLabel, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ctx) = self.label_ctx(cx) else { return; };
        if ctx.perms.is_read_only() { return; }
        let (tab_id, h_ep, p_ep, pid, client, lid, sub) =
            (self.tab_id, ctx.h_ep, ctx.p_ep, ctx.project.id, ctx.client, label.id, label.subscribed);
        self.mutation_task = Some(cx.spawn_in(window, async move |this, cx| {
            let res = spawn_tokio(async move {
                if sub { client.unsubscribe_label(pid, lid).await } else { client.subscribe_label(pid, lid).await }
                    .map_err(|e| format_mutation_error(&e))
            }).await;
            let _ = this.update_in(cx, |v, w, cx| {
                let (valid, active) = {
                    let cur = v.state.read(cx);
                    (cur.host_epoch == h_ep && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep), cur.active_tab_id == tab_id)
                };
                if !valid { return; }
                match res {
                    Ok(Ok(updated)) => {
                        if let Some(slot) = v.labels.iter_mut().find(|l| l.id == lid) {
                            slot.subscribed = updated.subscribed;
                        }
                        if active {
                            push_gl_toast(GlToast::info(if sub { "Unsubscribed from label" } else { "Subscribed to label" }), w, cx);
                        }
                        cx.notify();
                    }
                    Ok(Err(err)) | Err(err) => if active { push_gl_toast(GlToast::danger(err), w, cx); },
                }
            });
        }));
    }

    pub(super) fn toggle_priority(&mut self, label: ProjectLabel, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ctx) = self.label_ctx(cx) else { return; };
        if !ctx.perms.can_manage_labels() || !label.is_project_label { return; }
        let next_prio = if label.priority.is_some() { Some(None) } else { Some(Some(1)) };
        let (tab_id, h_ep, p_ep, pid, client, lid) =
            (self.tab_id, ctx.h_ep, ctx.p_ep, ctx.project.id, ctx.client, label.id);
        self.mutation_task = Some(cx.spawn_in(window, async move |this, cx| {
            let res = spawn_tokio(async move {
                client.update_label(pid, lid, &UpdateLabelInput { priority: next_prio, ..Default::default() })
                    .await.map_err(|e| format_mutation_error(&e))
            }).await;
            let _ = this.update_in(cx, |v, w, cx| {
                let (valid, active) = {
                    let cur = v.state.read(cx);
                    (cur.host_epoch == h_ep && cur.tab(tab_id).is_some_and(|t| t.project_epoch == p_ep), cur.active_tab_id == tab_id)
                };
                if !valid { return; }
                match res {
                    Ok(Ok(updated)) => {
                        if let Some(slot) = v.labels.iter_mut().find(|l| l.id == lid) {
                            slot.priority = updated.priority;
                        }
                        v.state.update(cx, |s, cx| s.notify_project_changed(pid, ProjectInvalidation::AFTER_LABEL_MUTATION, cx));
                        cx.notify();
                    }
                    Ok(Err(err)) | Err(err) => if active { push_gl_toast(GlToast::danger(err), w, cx); },
                }
            });
        }));
    }

    pub(super) fn unarchive_label(&mut self, label: ProjectLabel, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ctx) = self.label_ctx(cx) else { return; };
        if !ctx.perms.can_manage_labels() || !label.is_project_label { return; }
        let (h_ep, p_ep, pid, lid, client) = (ctx.h_ep, ctx.p_ep, ctx.project.id, label.id, ctx.client);
        self.spawn_label_reload(h_ep, p_ep, pid, async move {
            client.update_label(pid, lid, &UpdateLabelInput { archived: Some(false), ..Default::default() })
                .await.map(|_| "Label unarchived".into()).map_err(|e| format_mutation_error(&e))
        }, window, cx);
    }
}
