use std::sync::Arc;

use gpui_kit::{
    base::StyledExt as _,
    component::{
        button::{Button, ButtonVariants as _},
        input::{Input, InputState, Textarea, TextareaState},
        ActiveTheme as _, Disableable as _, Icon, Sizable as _,
    },
    div, px, AnyElement, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Subscription,
    TestSupportExt as _,
};

use crate::gitlab::{Branch, RepoTag};
use crate::nav::Screen;

use super::super::super::arc_spinner::ArcSpinner;
use super::super::super::pajamas_theme::status_color;
use super::super::super::ref_switcher::{
    render_ref_switcher, RefCommitChoice, RefSwitcherLayout, RefSwitcherProps, RefSwitcherState,
};
use super::super::super::safe_url::safe_open_url;
use super::tags::TagsView;

const GIT_TAGGING_DOCS_URL: &str = "https://git-scm.com/book/en/v2/Git-Basics-Tagging";

pub(super) struct NewTagForm {
    pub name_input: Entity<InputState>,
    pub message_input: Entity<TextareaState>,
    pub ref_switcher: RefSwitcherState,
    pub selected_ref: String,
    pub branch_matches: Vec<Branch>,
    pub tag_matches: Vec<RepoTag>,
    pub commit_matches: Vec<RefCommitChoice>,
    pub commit_searching: bool,
    pub error: Option<String>,
    pub submitting: bool,
    pub _subs: Vec<Subscription>,
}

fn merge_unique<T: Clone>(base: &[T], extra: &[T], key: impl Fn(&T) -> &str) -> Vec<T> {
    let mut out = base.to_vec();
    for item in extra {
        let k = key(item);
        if !out.iter().any(|existing| key(existing) == k) { out.push(item.clone()); }
    }
    out
}

pub(super) fn render_new_tag_view(view: &TagsView, cx: &mut Context<TagsView>) -> AnyElement {
    let Some(form) = view.new_form.as_ref() else {
        return div().into_any_element();
    };
    let (project_web, default_branch) = {
        let st = view.state.read(cx);
        let proj = st.tab(view.tab_id).and_then(|t| t.project.as_ref());
        (
            proj.map(|p| p.web_url.clone()).filter(|u| !u.is_empty()),
            proj.and_then(|p| p.default_branch.clone()),
        )
    };
    let theme = cx.theme();
    let failed = status_color("failed", theme.is_dark());
    let submitting = form.submitting;
    let weak_sel = cx.entity().downgrade();
    let st_copy = view.state.clone();

    let merged_branches = merge_unique(&view.branches, &form.branch_matches, |b| b.name.as_str());
    let merged_tags = merge_unique(&view.tags, &form.tag_matches, |t| t.name.as_str());
    let ref_picker = render_ref_switcher(
        RefSwitcherProps {
            id_prefix: "tag-new-ref",
            trigger_id: "tag-new-ref-select",
            current_ref: &form.selected_ref,
            default_branch: default_branch.as_deref(),
            branches: &merged_branches,
            tags: &merged_tags,
            commits: &form.commit_matches,
            searching_commits: form.commit_searching,
            layout: RefSwitcherLayout::form_field(submitting),
            state: &form.ref_switcher,
            on_select: Arc::new(move |git_ref, _, cx| {
                let _ = weak_sel.update(cx, |v, cx| v.select_new_tag_ref(git_ref, cx));
            }),
            on_copy: Some(Arc::new(move |git_ref, cx| {
                st_copy.update(cx, |s, cx| s.set_status(format!("Copied ref {git_ref}"), cx));
            })),
        },
        cx,
    );

    let st_rel = view.state.clone();
    let new_release_url = project_web.map(|u| format!("{}/-/releases/new", u.trim_end_matches('/')));
    let description = div()
        .flex().flex_wrap().items_center().text_xs().text_color(theme.muted_foreground)
        .child("Do you want to create a release with the new tag? You can do that in the\u{00A0}")
        .child(
            div()
                .id("tag-new-release-link")
                .cursor_pointer().text_color(theme.link).hover(|s| s.text_color(theme.link_hover))
                .on_click(move |_, _, cx| {
                    if let Some(url) = new_release_url.as_deref() {
                        let _ = safe_open_url(url);
                    } else {
                        st_rel.update(cx, |s, cx| s.set_screen(Screen::Releases, cx));
                    }
                })
                .child("new release page")
                .test_support(),
        )
        .child(".");

    let error_banner = form.error.clone().map(|msg| {
        div()
            .id("tag-new-error")
            .w_full().px_3().py_2p5().rounded_md()
            .bg(failed.opacity(0.12)).border_1().border_color(failed.opacity(0.45))
            .flex().items_center().justify_between().gap_2()
            .child(
                div().flex().items_center().gap_2().min_w_0()
                    .child(Icon::empty().path("icons/glab-status-failed.svg").size_4().text_color(failed).flex_shrink_0())
                    .child(div().text_xs().text_color(theme.foreground).child(msg)),
            )
            .child(
                Button::new("tag-new-error-dismiss").ghost().xsmall().label("×")
                    .on_click(cx.listener(|v, _, _, cx| v.dismiss_new_tag_error(cx))),
            )
            .test_support()
    });

    let form_body = div()
        .id("new-tag-form")
        .w_full().flex().flex_col().gap_4()
        .children(error_banner)
        .child(
            div().w_full().flex().flex_col().gap_2()
                .child(div().text_sm().font_semibold().text_color(theme.foreground).child("Tag name"))
                .child(div().id("tag-name-field").w_full().child(Input::new(&form.name_input).small()).test_support()),
        )
        .child(
            div().w_full().flex().flex_col().gap_2()
                .child(div().text_sm().font_semibold().text_color(theme.foreground).child("Create from"))
                .child(div().flex().items_center().child(ref_picker))
                .child(div().text_xs().text_color(theme.muted_foreground).child("Existing branch name, tag, or commit SHA")),
        )
        .child(
            div().w_full().flex().flex_col().gap_2()
                .child(div().text_sm().font_semibold().text_color(theme.foreground).child("Message"))
                .child(div().id("tag-message-field").w_full().child(Textarea::new(&form.message_input).h(px(120.))).test_support())
                .child(
                    div().flex().flex_wrap().items_center().text_xs().text_color(theme.muted_foreground)
                        .child("Optionally, add a message to the tag. Leaving this blank creates a\u{00A0}")
                        .child(
                            div()
                                .id("tag-new-lightweight-link")
                                .cursor_pointer().text_color(theme.link).hover(|s| s.text_color(theme.link_hover))
                                .on_click(|_, _, _| { let _ = safe_open_url(GIT_TAGGING_DOCS_URL); })
                                .child("lightweight tag.")
                                .test_support(),
                        ),
                ),
        )
        .child(
            div().pt_1().flex().items_center().gap_2()
                .child(
                    Button::new("tag-new-submit").primary().small().disabled(submitting)
                        .label(if submitting { "Creating…" } else { "Create tag" })
                        .on_click(cx.listener(|v, _, _, cx| v.submit_new_tag(cx))),
                )
                .child(
                    Button::new("tag-new-cancel").outline().small().disabled(submitting).label("Cancel")
                        .on_click(cx.listener(|v, _, _, cx| v.cancel_new_tag(cx))),
                )
                .children(submitting.then(|| ArcSpinner::new().xsmall())),
        )
        .test_support();

    div()
        .id("tags-new-screen")
        .size_full().flex().flex_col().items_center().px_6().pt_3().overflow_hidden()
        .child(
            div().id("tags-new-scroll").w_full().max_w(px(1200.)).flex_1().min_h_0().overflow_y_scroll().pr_1().pb_8()
                .child(
                    div().w_full().flex().flex_col().gap_4()
                        .child(
                            div().flex().flex_col().gap_1p5()
                                .child(div().text_2xl().font_bold().text_color(theme.foreground).child("New tag"))
                                .child(description),
                        )
                        .child(form_body),
                ),
        )
        .test_support()
        .into_any_element()
}
