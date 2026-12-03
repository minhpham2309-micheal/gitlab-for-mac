use std::time::Duration;

use gpui_kit::{
    component::input::{InputEvent, InputState, TextareaState},
    AppContext as _, Context, Focusable as _, Window,
};

use crate::gitlab::{is_commit_sha_query, validate_tag_name};
use crate::runtime::spawn_tokio;

use super::super::super::ref_switcher::{RefCommitChoice, RefSwitcherState};
use super::super::super::state::ProjectInvalidation;
use super::tags::TagsView;
use super::tags_new::NewTagForm;

const COMMIT_LOOKUP_DEBOUNCE: Duration = Duration::from_millis(180);

impl TagsView {
    pub fn open_new_tag_form(&mut self, from_ref: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_create_tag(cx) { return; }
        let selected_ref = from_ref
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty())
            .or_else(|| {
                let st = self.state.read(cx);
                let tab = st.tab(self.tab_id)?;
                tab.project.as_ref().and_then(|p| p.default_branch.clone()).filter(|s| !s.is_empty())
                    .or_else(|| Some(tab.current_ref_or_default()))
            })
            .unwrap_or_else(|| "main".into());

        let name_input = cx.new(|cx| InputState::new(window, cx));
        let message_input = cx.new(|cx| TextareaState::new(window, cx));
        let ref_switcher = RefSwitcherState::new(window, cx);
        let sub_name = cx.subscribe_in(&name_input, window, |this, _, ev: &InputEvent, _, cx| match ev {
            InputEvent::Change => {
                if let Some(f) = this.new_form.as_mut() && f.error.is_some() { f.error = None; cx.notify(); }
            }
            InputEvent::PressEnter { .. } => this.submit_new_tag(cx),
            _ => {}
        });
        let sub_ref = cx.subscribe_in(&ref_switcher.search_input, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) { this.on_ref_search_changed(cx); }
        });
        name_input.focus_handle(cx).focus(window, cx);
        self.create_task = None;
        self.commit_lookup_task = None;
        self.new_form = Some(NewTagForm {
            name_input, message_input, ref_switcher, selected_ref,
            branch_matches: Vec::new(), tag_matches: Vec::new(),
            commit_matches: Vec::new(), commit_searching: false, error: None, submitting: false,
            _subs: vec![sub_name, sub_ref],
        });
        self.sync_summary(cx);
        if self.branches.is_empty() { self.load_branches(cx); }
        cx.notify();
    }

    pub fn cancel_new_tag(&mut self, cx: &mut Context<Self>) {
        if self.new_form.is_none() { return; }
        (self.new_form, self.create_task, self.commit_lookup_task) = (None, None, None);
        self.sync_summary(cx);
        cx.notify();
    }

    pub(super) fn select_new_tag_ref(&mut self, git_ref: String, cx: &mut Context<Self>) {
        if let Some(form) = self.new_form.as_mut() {
            if let Some(br) = form.branch_matches.iter().find(|b| b.name == git_ref).cloned()
                && !self.branches.iter().any(|b| b.name == br.name)
            {
                self.branches.push(br);
            }
            form.selected_ref = git_ref;
            form.branch_matches.clear();
            form.tag_matches.clear();
            form.commit_matches.clear();
            form.commit_searching = false;
            form.error = None;
            cx.notify();
        }
    }

    pub(super) fn dismiss_new_tag_error(&mut self, cx: &mut Context<Self>) {
        if let Some(form) = self.new_form.as_mut() {
            form.error = None;
            cx.notify();
        }
    }

    pub(super) fn on_ref_search_changed(&mut self, cx: &mut Context<Self>) {
        let query = match self.new_form.as_ref() {
            Some(f) => f.ref_switcher.search_input.read(cx).value().trim().to_string(),
            None => return,
        };
        self.commit_lookup_task = None;
        if query.is_empty() {
            if let Some(f) = self.new_form.as_mut() {
                f.branch_matches.clear();
                f.tag_matches.clear();
                f.commit_matches.clear();
                f.commit_searching = false;
            }
            cx.notify();
            return;
        }
        let wants_commit = is_commit_sha_query(&query);
        let q_lower = query.to_ascii_lowercase();
        let local_commit = wants_commit.then(|| {
            self.tags.iter().filter_map(|t| t.commit.as_ref())
                .find(|c| c.id.to_ascii_lowercase().starts_with(&q_lower))
                .map(|c| RefCommitChoice { sha: c.id.clone(), short_id: c.display_short_id().to_string() })
                .or_else(|| {
                    self.branches.iter().filter_map(|b| b.commit.as_ref())
                        .find(|c| c.id.to_ascii_lowercase().starts_with(&q_lower))
                        .map(|c| RefCommitChoice { sha: c.id.clone(), short_id: c.display_short_id().to_string() })
                })
        }).flatten();

        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode {
            if let Some(f) = self.new_form.as_mut() {
                f.branch_matches.clear();
                f.tag_matches.clear();
                f.commit_matches = local_commit.into_iter().collect();
                f.commit_searching = false;
            }
            cx.notify();
            return;
        }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let fetch_commit = wants_commit && local_commit.is_none();
        if let Some(f) = self.new_form.as_mut() {
            f.commit_matches = local_commit.into_iter().collect();
            f.commit_searching = true;
        }
        cx.notify();
        let query_req = query.clone();
        self.commit_lookup_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                tokio::time::sleep(COMMIT_LOOKUP_DEBOUNCE).await;
                let (branches, tags, commit) = tokio::join!(
                    client.search_branches(project.id, &query_req),
                    client.search_tags(project.id, &query_req),
                    async {
                        if fetch_commit { client.repo_commit_detail(project.id, &query_req).await.ok() } else { None }
                    },
                );
                (branches.unwrap_or_default(), tags.unwrap_or_default(), commit)
            }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                let Some(f) = v.new_form.as_mut() else { return; };
                if f.ref_switcher.search_input.read(cx).value().trim() != query { return; }
                f.commit_searching = false;
                if let Ok((branches, tags, commit)) = res {
                    f.branch_matches = branches;
                    f.tag_matches = tags;
                    if let Some(c) = commit {
                        f.commit_matches = vec![RefCommitChoice { sha: c.id.clone(), short_id: c.display_short_id().to_string() }];
                    }
                }
                cx.notify();
            });
        }));
    }

    pub fn submit_new_tag(&mut self, cx: &mut Context<Self>) {
        if !self.can_create_tag(cx) { return; }
        let (tag_name, git_ref, message) = match self.new_form.as_ref() {
            Some(f) if !f.submitting => (
                f.name_input.read(cx).value().to_string(),
                f.selected_ref.trim().to_string(),
                f.message_input.read(cx).value().to_string(),
            ),
            _ => return,
        };
        if let Err(msg) = validate_tag_name(&tag_name) {
            if let Some(f) = self.new_form.as_mut() { f.error = Some(msg.into()); }
            cx.notify();
            return;
        }
        if git_ref.is_empty() {
            if let Some(f) = self.new_form.as_mut() { f.error = Some("Target is empty".into()); }
            cx.notify();
            return;
        }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        if st.offline_mode {
            if let Some(f) = self.new_form.as_mut() { f.error = Some("Cannot create tags while offline.".into()); }
            cx.notify();
            return;
        }
        let Some(tab) = st.tab(tab_id) else { return; };
        let (Some(client), Some(project)) = (st.gitlab.clone(), tab.project.clone()) else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        if let Some(f) = self.new_form.as_mut() { f.submitting = true; f.error = None; }
        cx.notify();
        self.create_task = Some(cx.spawn(async move |this, cx| {
            let res = spawn_tokio(async move {
                let msg_opt = (!message.trim().is_empty()).then_some(message.as_str());
                client.create_tag(project.id, &tag_name, &git_ref, msg_opt).await.map_err(|e| e.api_message())
            }).await;
            let _ = this.update(cx, |v, cx| {
                let cur = v.state.read(cx);
                if cur.host_epoch != h_ep || cur.tab(tab_id).is_none_or(|t| t.project_epoch != p_ep) { return; }
                match res {
                    Ok(Ok(created)) => {
                        let created_name = created.name.clone();
                        (v.new_form, v.commit_lookup_task) = (None, None);
                        v.tags.retain(|t| t.name != created_name);
                        v.tags.insert(0, created);
                        v.sync_summary(cx);
                        v.state.update(cx, |s, cx| {
                            s.set_tab_status(tab_id, format!("Created tag {created_name}"), cx);
                            s.notify_project_changed(project.id, ProjectInvalidation::AFTER_TAG_MUTATION, cx);
                        });
                        v.load(cx);
                    }
                    Ok(Err(err)) | Err(err) => {
                        if let Some(f) = v.new_form.as_mut() { f.submitting = false; f.error = Some(err.clone()); }
                        v.state.update(cx, |s, cx| s.set_tab_status(tab_id, err, cx));
                        cx.notify();
                    }
                }
            });
        }));
    }
}
