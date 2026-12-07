use std::future::Future;

use gpui_kit::{div, px, Context, IntoElement as _, ParentElement as _, Styled as _, Window};

use crate::gitlab::{ProjectLabel, UpdateLabelInput};
use crate::nav::Screen;
use crate::runtime::spawn_tokio;

use super::super::super::confirm::{open_guarded_destructive_confirm, DestructiveConfirm};
use super::super::super::pajamas::{
    components::{push_gl_toast, GlButtonVariant, GlModal, GlModalSize, GlModalVariant, GlToast},
    foundations::{BorderRadius, SpacingScale, TypeScale},
    patterns::DestructiveConfirmTier,
    tokens::ActivePajamasTokens as _,
};
use super::super::super::state::ProjectInvalidation;
use super::labels::LabelsView;
use super::labels_actions::LabelCtx;
use super::members_editor::format_mutation_error;

struct LabelConfirmSpec {
    req: DestructiveConfirm,
    tier: DestructiveConfirmTier,
    require_promote: bool,
}

impl LabelsView {
    pub(super) fn spawn_label_reload<F>(
        &mut self,
        h_ep: u64,
        p_ep: u64,
        pid: u64,
        fut: F,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) where
        F: Future<Output = Result<String, String>> + Send + 'static,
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
                    Ok(Ok(msg)) => {
                        if active { push_gl_toast(GlToast::success(msg), w, cx); }
                        v.state.update(cx, |s, cx| s.notify_project_changed(pid, ProjectInvalidation::AFTER_LABEL_MUTATION, cx));
                        v.load_labels(cx);
                    }
                    Ok(Err(err)) | Err(err) => if active { push_gl_toast(GlToast::danger(err), w, cx); },
                }
            });
        }));
    }

    fn open_label_confirm(
        &self,
        ctx: &LabelCtx,
        spec: LabelConfirmSpec,
        on_confirm: impl Fn(&mut Window, &mut gpui_kit::App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (st_g, tab_id, h_ep, p_ep, need_promote) =
            (self.state.clone(), self.tab_id, ctx.h_ep, ctx.p_ep, spec.require_promote);
        open_guarded_destructive_confirm(
            spec.req,
            spec.tier,
            move |cx| {
                let r = st_g.read(cx);
                r.is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::Labels)
                    && r.tab(tab_id).is_some_and(|t| {
                        if need_promote { t.project_permissions.can_promote_labels() }
                        else { t.project_permissions.can_manage_labels() }
                    })
            },
            on_confirm,
            window,
            cx,
        );
    }

    pub(super) fn confirm_archive_label(&mut self, label: ProjectLabel, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ctx) = self.label_ctx(cx) else { return; };
        if !ctx.perms.can_manage_labels() || !label.is_project_label { return; }
        let (weak, h_ep, p_ep, pid, lid, client) =
            (cx.entity().downgrade(), ctx.h_ep, ctx.p_ep, ctx.project.id, label.id, ctx.client.clone());
        let spec = LabelConfirmSpec {
            req: DestructiveConfirm {
                title: "Archive label".into(), action_label: "Archive label".into(), host: ctx.host.clone(),
                project: ctx.project.path_with_namespace.clone(), target: label.name,
                detail: "Archived labels can no longer be applied to new issues or merge requests.".into(),
            },
            tier: DestructiveConfirmTier::Standard,
            require_promote: false,
        };
        self.open_label_confirm(&ctx, spec, move |w, cx| {
            let c = client.clone();
            let _ = weak.update(cx, |v, cx| v.spawn_label_reload(h_ep, p_ep, pid, async move {
                c.update_label(pid, lid, &UpdateLabelInput { archived: Some(true), ..Default::default() })
                    .await.map(|_| "Label archived".into()).map_err(|e| format_mutation_error(&e))
            }, w, cx));
        }, window, cx);
    }

    pub(super) fn confirm_promote_label(&mut self, label: ProjectLabel, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ctx) = self.label_ctx(cx) else { return; };
        if !ctx.perms.can_promote_labels() || !label.is_project_label { return; }
        let (weak, h_ep, p_ep, pid, lid, client) =
            (cx.entity().downgrade(), ctx.h_ep, ctx.p_ep, ctx.project.id, label.id, ctx.client.clone());
        let expected = label.name.clone();
        let spec = LabelConfirmSpec {
            req: DestructiveConfirm {
                title: "Promote to group label".into(), action_label: "Promote label".into(), host: ctx.host.clone(),
                project: ctx.project.path_with_namespace.clone(), target: label.name,
                detail: "Promoting a label moves it to the parent group for all sibling projects. This cannot be undone.".into(),
            },
            tier: DestructiveConfirmTier::TypedName { expected: expected.into() },
            require_promote: true,
        };
        self.open_label_confirm(&ctx, spec, move |w, cx| {
            let c = client.clone();
            let _ = weak.update(cx, |v, cx| v.spawn_label_reload(h_ep, p_ep, pid, async move {
                c.promote_label(pid, lid).await.map(|_| "Label promoted to group".into()).map_err(|e| format_mutation_error(&e))
            }, w, cx));
        }, window, cx);
    }

    pub(super) fn confirm_delete_label(&mut self, label: ProjectLabel, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ctx) = self.label_ctx(cx) else { return; };
        if !ctx.perms.can_manage_labels() || !label.is_project_label { return; }
        let (weak, h_ep, p_ep, pid, lid, client) =
            (cx.entity().downgrade(), ctx.h_ep, ctx.p_ep, ctx.project.id, label.id, ctx.client.clone());
        let spec = LabelConfirmSpec {
            req: DestructiveConfirm {
                title: "Delete label".into(), action_label: "Delete label".into(), host: ctx.host.clone(),
                project: ctx.project.path_with_namespace.clone(), target: label.name,
                detail: "Deleting this label permanently removes it from all issues and merge requests.".into(),
            },
            tier: DestructiveConfirmTier::Standard,
            require_promote: false,
        };
        self.open_label_confirm(&ctx, spec, move |w, cx| {
            let c = client.clone();
            let _ = weak.update(cx, |v, cx| v.spawn_label_reload(h_ep, p_ep, pid, async move {
                c.delete_label(pid, lid).await.map(|()| "Label deleted".into()).map_err(|e| format_mutation_error(&e))
            }, w, cx));
        }, window, cx);
    }

    pub(super) fn confirm_generate_default_labels(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ctx) = self.label_ctx(cx) else { return; };
        if !ctx.perms.can_manage_labels() { return; }
        let (host, proj_path, pid, h_ep, p_ep, tab_id, client, st_ok, weak) = (
            ctx.host, ctx.project.path_with_namespace, ctx.project.id, ctx.h_ep, ctx.p_ep,
            self.tab_id, ctx.client, self.state.clone(), cx.entity().downgrade(),
        );
        GlModal::new("Generate a default set of labels")
            .size(GlModalSize::Md).variant(GlModalVariant::Confirm).dismissible(true).cancel_label("Cancel")
            .body(move |_, cx| {
                let t = cx.pajamas();
                div().flex().flex_col().gap(px(SpacingScale::S3))
                    .child(div().p(px(SpacingScale::S3)).rounded(BorderRadius::Md.px()).bg(t.bg_subtle.hsla())
                        .border_1().border_color(t.border_subtle.hsla()).flex().flex_col().gap(px(4.0))
                        .text_size(TypeScale::S200.px()).child(format!("Host: {host}")).child(format!("Project: {proj_path}")))
                    .child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())
                        .child("Create the 8 standard GitLab labels (bug, confirmed, critical, discussion, documentation, enhancement, suggestion, support). Existing labels are preserved."))
                    .into_any_element()
            })
            .primary_action("Generate labels", GlButtonVariant::Confirm, move |_, w, cx| {
                let valid = {
                    let r = st_ok.read(cx);
                    r.is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::Labels)
                        && r.tab(tab_id).is_some_and(|t| t.project_permissions.can_manage_labels())
                };
                if !valid { return true; }
                let c = client.clone();
                let _ = weak.update(cx, |v, cx| v.spawn_label_reload(h_ep, p_ep, pid, async move {
                    c.generate_default_labels(pid).await.map(|n| format!("Created {n} default label(s)")).map_err(|e| format_mutation_error(&e))
                }, w, cx));
                true
            })
            .open(window, cx);
    }
}
