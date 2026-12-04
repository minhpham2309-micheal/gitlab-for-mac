use gpui_kit::{component::diff::DiffLinePosition, Context, Window};

use crate::gpui_app::pajamas::components::{push_gl_toast, GlToast};
use crate::runtime::spawn_tokio;

use super::annotations::resolve_diff_position;
use super::detail_loader::apply_mergeability_snapshot_live;
use super::realtime_flush::{DIRTY_DETAIL, DIRTY_DIFFS_COMMITS};
use super::MergeRequestsView;

impl MergeRequestsView {
    pub fn open_inline_composer(
        &mut self,
        pos: DiffLinePosition,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.selected.as_ref().is_some_and(|m| self.mr_permissions(m, cx).can_comment) { return; }
        self.inline_target = Some(pos);
        self.inline_input.update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.notify();
    }

    pub fn cancel_inline_composer(&mut self, cx: &mut Context<Self>) {
        self.inline_target = None;
        if self.diff_reload_pending { self.mark_mr_dirty(DIRTY_DETAIL | DIRTY_DIFFS_COMMITS, cx); }
        cx.notify();
    }

    pub fn start_reply(&mut self, disc_id: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.as_ref().is_some_and(|m| self.mr_permissions(m, cx).can_comment) { return; }
        self.replying_to = Some(disc_id);
        self.reply_input.update(cx, |inp, cx| inp.set_value("", window, cx));
        self.overview_list.remeasure();
        cx.notify();
    }

    pub fn cancel_reply(&mut self, cx: &mut Context<Self>) {
        self.replying_to = None;
        self.overview_list.remeasure();
        cx.notify();
    }

    pub fn append_comment_snippet(&mut self, snippet: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut next = self.comment_input.read(cx).value().to_string();
        next.push_str(snippet);
        self.comment_input.update(cx, |inp, cx| inp.set_value(next, window, cx));
        cx.notify();
    }

    pub(crate) fn unresolved_thread_indices(&self) -> Vec<usize> {
        self.cached_activity
            .iter()
            .enumerate()
            .filter_map(|(ix, entry)| {
                let super::cache::ActivityEntry::Thread { discussion_ix } = entry else { return None; };
                let disc = self.discussions.get(*discussion_ix)?;
                let first = disc.notes.iter().find(|n| !n.system)?;
                (first.resolvable && !first.resolved).then_some(3 + ix)
            })
            .collect()
    }

    pub(crate) fn jump_to_open_thread(&mut self, step: isize, cx: &mut Context<Self>) {
        let targets = self.unresolved_thread_indices();
        if targets.is_empty() { return; }
        self.active_tab = 0;
        let len = targets.len();
        let next = if step == 0 {
            0
        } else {
            (self.open_thread_cursor as isize + step).rem_euclid(len as isize) as usize
        };
        self.open_thread_cursor = next;
        self.overview_list.scroll_to_reveal_item(targets[next]);
        cx.notify();
    }

    pub fn jump_to_comment_composer(&mut self, cx: &mut Context<Self>) {
        self.active_tab = 0;
        self.overview_list.scroll_to_reveal_item(3 + self.cached_activity.len());
        cx.notify();
    }

    pub fn submit_mr_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let body = self.comment_input.read(cx).value().trim().to_string();
        if body.is_empty() { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(mr), Some(client), Some(project)) =
            (self.selected.clone(), st.gitlab.clone(), tab.project.clone())
        else { return; };
        if !self.mr_permissions(&mr, cx).can_comment { return; }
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, mr.iid);
        self.comment_input.update(cx, |inp, cx| inp.set_value("", window, cx));
        self.mutation_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                client.create_mr_discussion(project.id, iid, &body, None).await.map_err(|e| e.to_string())
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                let cur = view.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || view.selected.as_ref().map(|m| m.iid) != Some(iid) {
                    return;
                }
                match res {
                    Ok(Ok(disc)) => if !view.discussions.iter().any(|d| d.id == disc.id) {
                        view.discussions.push(disc);
                        view.update_activity_cache_live();
                    },
                    Ok(Err(err)) | Err(err) => view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
                cx.notify();
            });
        }));
    }

    pub fn submit_inline_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let body = self.inline_input.read(cx).value().trim().to_string();
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(target), Some(mr), Some(client), Some(project)) =
            (self.inline_target.clone(), self.selected.clone(), st.gitlab.clone(), tab.project.clone())
        else { return; };
        if body.is_empty() || !self.mr_permissions(&mr, cx).can_comment { return; }
        let Some(refs) = mr.diff_refs.as_ref() else {
            push_gl_toast(GlToast::warning("MR diff_refs not ready yet"), window, cx);
            return;
        };
        let Some(position) = resolve_diff_position(&self.raw_diffs, &target, refs) else {
            push_gl_toast(GlToast::warning("Could not map diff line to GitLab position"), window, cx);
            return;
        };
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, mr.iid);
        self.inline_target = None;
        self.inline_input.update(cx, |inp, cx| inp.set_value("", window, cx));
        if self.diff_reload_pending { self.mark_mr_dirty(DIRTY_DETAIL | DIRTY_DIFFS_COMMITS, cx); }
        self.mutation_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                client.create_mr_discussion(project.id, iid, &body, Some(position)).await.map_err(|e| e.to_string())
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                let cur = view.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || view.selected.as_ref().map(|m| m.iid) != Some(iid) {
                    return;
                }
                match res {
                    Ok(Ok(disc)) => if !view.discussions.iter().any(|d| d.id == disc.id) {
                        view.discussions.push(disc);
                        view.update_activity_cache_live();
                    },
                    Ok(Err(err)) | Err(err) => view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
                cx.notify();
            });
        }));
    }

    pub fn submit_reply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let body = self.reply_input.read(cx).value().trim().to_string();
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(disc_id), Some(mr), Some(client), Some(project)) =
            (self.replying_to.take(), self.selected.clone(), st.gitlab.clone(), tab.project.clone())
        else { return; };
        if body.is_empty() || !self.mr_permissions(&mr, cx).can_comment { return; }
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, mr.iid);
        self.reply_input.update(cx, |inp, cx| inp.set_value("", window, cx));
        self.mutation_task = Some(cx.spawn(async move |this, cx| {
            let id_copy = disc_id.clone();
            let res = spawn_tokio(async move {
                client.reply_mr_discussion(project.id, iid, &disc_id, &body).await.map_err(|e| e.to_string())
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                let cur = view.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || view.selected.as_ref().map(|m| m.iid) != Some(iid) {
                    return;
                }
                match res {
                    Ok(Ok(note)) => {
                        if let Some(d) = view.discussions.iter_mut().find(|d| d.id == id_copy)
                            && !d.notes.iter().any(|n| n.id == note.id)
                        {
                            d.notes.push(note);
                        }
                        view.overview_list.remeasure();
                    }
                    Ok(Err(err)) | Err(err) => view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
                cx.notify();
            });
        }));
    }

    pub fn resolve_discussion(&mut self, disc_id: String, resolved: bool, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(mr), Some(client), Some(project)) =
            (self.selected.clone(), st.gitlab.clone(), tab.project.clone())
        else { return; };
        if !self.mr_permissions(&mr, cx).can_resolve_discussions { return; }
        let (h_ep, p_ep, iid) = (st.host_epoch, tab.project_epoch, mr.iid);
        self.detail_refresh_gen = self.detail_refresh_gen.wrapping_add(1);
        self.mutation_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                let updated = client.resolve_mr_discussion(project.id, iid, &disc_id, resolved).await.map_err(|e| e.to_string())?;
                let (detail, snap) = tokio::join!(
                    client.merge_request_detail(project.id, iid),
                    client.mr_mergeability_checks(&project.path_with_namespace, iid),
                );
                Ok::<_, String>((updated, detail.ok(), snap))
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                let cur = view.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) || view.selected.as_ref().map(|m| m.iid) != Some(iid) {
                    return;
                }
                match res {
                    Ok(Ok((updated, fresh_mr, snap))) => {
                        if let Some(d) = view.discussions.iter_mut().find(|d| d.id == updated.id) {
                            *d = updated;
                        }
                        if let Some(mut fresh) = fresh_mr {
                            apply_mergeability_snapshot_live(&mut fresh, &mut view.mergeability_checks, snap);
                            view.selected = Some(fresh);
                        }
                        view.overview_list.remeasure();
                    }
                    Ok(Err(err)) | Err(err) => view.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx)),
                }
                cx.notify();
            });
        }));
    }
}
