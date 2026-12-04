use std::path::PathBuf;

use gpui_kit::{
    component::input::InputState,
    App, Context, Entity, Subscription, Task, Window,
};

use crate::gitlab::{tag_archive_filename, ArchiveFormat};
use crate::gpui_app::pajamas::components::{push_gl_toast, GlToast};
use crate::runtime::spawn_tokio;

use super::super::super::state::ProjectInvalidation;
use super::tags::TagsView;

pub(super) struct DeleteConfirmState {
    pub input: Entity<InputState>,
    pub _sub: Subscription,
}

#[derive(Default)]
pub(super) struct TagManageState {
    pub delete_task: Option<Task<()>>,
    pub download_task: Option<Task<()>>,
    pub deleting_tag: Option<String>,
    pub downloading_tag: Option<String>,
    pub delete_confirm: Option<DeleteConfirmState>,
    pub download_dir_override: Option<PathBuf>,
}

impl TagManageState {
    pub fn reset(&mut self) {
        self.delete_task = None;
        self.download_task = None;
        self.deleting_tag = None;
        self.downloading_tag = None;
        self.delete_confirm = None;
    }
}

impl TagsView {
    pub(super) fn can_delete_tag(&self, cx: &App) -> bool {
        self.state.read(cx).tab(self.tab_id).is_some_and(|t| t.project_permissions.can_delete_tag())
    }

    pub(super) fn can_delete_protected_tag(&self, cx: &App) -> bool {
        self.state.read(cx).tab(self.tab_id).is_some_and(|t| t.project_permissions.can_delete_protected_tag())
    }

    pub fn deleting_tag(&self) -> Option<&str> { self.manage.deleting_tag.as_deref() }
    pub fn downloading_tag(&self) -> Option<&str> { self.manage.downloading_tag.as_deref() }
    pub fn set_fixture_download_dir(&mut self, dir: PathBuf) { self.manage.download_dir_override = Some(dir); }

    pub fn set_fixture_delete_confirm(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(st) = self.manage.delete_confirm.as_ref() {
            st.input.update(cx, |i, cx| i.set_value(value.to_string(), window, cx));
            cx.refresh_windows();
        }
    }

    pub(super) fn execute_delete_tag(&mut self, tag_name: String, is_protected: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_delete_tag(cx) || (is_protected && !self.can_delete_protected_tag(cx)) { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode {
            push_gl_toast(GlToast::warning("Cannot delete tags while offline."), window, cx);
            self.state.update(cx, |s, cx| s.set_tab_status(tab_id, "Cannot delete tags while offline.", cx));
            return;
        }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        self.manage.deleting_tag = Some(tag_name.clone());
        cx.notify();
        let req_name = tag_name.clone();
        self.manage.delete_task = Some(cx.spawn_in(window, async move |this, cx| {
            let res = spawn_tokio(async move {
                client.delete_tag(project.id, &req_name).await.map_err(|e| e.api_message())
            }).await;
            let _ = this.update_in(cx, |v, win, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                v.manage.deleting_tag = None;
                match res {
                    Ok(Ok(())) => {
                        v.tags.retain(|t| t.name != tag_name);
                        let msg = format!("Deleted tag {tag_name}");
                        push_gl_toast(GlToast::success(msg.clone()), win, cx);
                        v.state.update(cx, |s, cx| {
                            s.set_tab_status(tab_id, msg, cx);
                            s.notify_project_changed(project.id, ProjectInvalidation::AFTER_TAG_MUTATION, cx);
                        });
                        v.load(cx);
                    }
                    Ok(Err(err)) | Err(err) => {
                        push_gl_toast(GlToast::danger(err.clone()), win, cx);
                        v.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx));
                        cx.notify();
                    }
                }
            });
        }));
    }

    pub(super) fn download_tag_archive(&mut self, tag_name: String, format: ArchiveFormat, window: &mut Window, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode {
            push_gl_toast(GlToast::warning("Cannot download archive while offline."), window, cx);
            self.state.update(cx, |s, cx| s.set_tab_status(tab_id, "Cannot download archive while offline.", cx));
            return;
        }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let slug = project.path_with_namespace.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or(&project.name).to_string();
        let filename = tag_archive_filename(&slug, &tag_name, format);
        let override_dir = self.manage.download_dir_override.clone();
        self.manage.downloading_tag = Some(tag_name.clone());
        let start_msg = format!("Downloading {filename}…");
        push_gl_toast(GlToast::info(start_msg.clone()), window, cx);
        self.state.update(cx, |s, cx| s.set_tab_status(tab_id, start_msg, cx));
        cx.notify();
        self.manage.download_task = Some(cx.spawn_in(window, async move |this, cx| {
            let res = spawn_tokio(async move {
                let fut = match override_dir {
                    Some(dir) => client.download_tag_archive_to(project.id, &slug, &tag_name, format, &dir).await,
                    None => client.download_tag_archive(project.id, &slug, &tag_name, format).await,
                };
                fut.map_err(|e| e.api_message())
            }).await;
            let _ = this.update_in(cx, |v, win, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                v.manage.downloading_tag = None;
                match res {
                    Ok(Ok(saved)) => {
                        push_gl_toast(GlToast::success(format!("Saved {filename}")), win, cx);
                        v.state.update(cx, |s, cx| s.set_tab_status(tab_id, format!("Saved archive to {saved}"), cx));
                    }
                    Ok(Err(err)) | Err(err) => {
                        push_gl_toast(GlToast::danger(err.clone()), win, cx);
                        v.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx));
                    }
                }
                cx.notify();
            });
        }));
    }
}
