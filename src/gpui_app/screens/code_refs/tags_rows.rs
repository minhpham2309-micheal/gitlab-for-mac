use gpui_kit::{
    base::StyledExt as _,
    component::{
        button::{Button, ButtonVariants as _},
        ActiveTheme as _, Icon, IconName,
    },
    div, px, rgb, ClipboardItem, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _,
};

use crate::gitlab::time_util::format_relative;
use crate::gitlab::{match_ref_pipeline, Pipeline, RepoTag};
use crate::gpui_app::pajamas::components::{push_gl_toast, GlToast};
use crate::nav::Screen;

use super::super::super::markdown::{safe_markdown, MarkdownProjectContext};
use super::super::super::state::AppState;
use super::tags::TagsView;
use super::tags_row_actions::render_tag_row_actions;

pub(super) struct TagRowCtx<'a> {
    pub pipelines: &'a [Pipeline],
    pub any_has_pipeline: bool,
    pub project_web: Option<&'a str>,
    pub md_ctx: MarkdownProjectContext,
    pub can_create: bool,
    pub can_delete: bool,
    pub can_delete_protected: bool,
    pub deleting_tag: Option<&'a str>,
    pub downloading_tag: Option<&'a str>,
    pub state: &'a Entity<AppState>,
}

pub(super) fn render_tag_list(
    rows: &[RepoTag],
    view: &TagsView,
    project_web: Option<&str>,
    can_create: bool,
    cx: &Context<TagsView>,
) -> impl IntoElement + use<> {
    let any_has_pipeline = rows.iter().any(|tag| {
        let sha = tag.commit.as_ref().map(|c| c.id.as_str()).filter(|s| !s.is_empty()).or(tag.target.as_deref());
        match_ref_pipeline(&tag.name, sha, &view.pipelines).is_some()
    });
    let md_ctx = MarkdownProjectContext::from_tab(view.state.read(cx), view.tab_id, cx);
    let ctx = TagRowCtx {
        pipelines: &view.pipelines,
        any_has_pipeline,
        project_web,
        md_ctx,
        can_create,
        can_delete: view.can_delete_tag(cx),
        can_delete_protected: view.can_delete_protected_tag(cx),
        deleting_tag: view.manage.deleting_tag.as_deref(),
        downloading_tag: view.manage.downloading_tag.as_deref(),
        state: &view.state,
    };
    let list: Vec<_> = rows.iter().enumerate().map(|(ix, tag)| render_tag_row(ix, tag, &ctx, cx)).collect();
    div().w_full().flex().flex_col().pb_6().children(list)
}

fn copy_note_button(
    id: String,
    tooltip: &'static str,
    status_msg: &'static str,
    text: String,
    state: Entity<AppState>,
) -> Button {
    Button::new(SharedString::from(id))
        .ghost()
        .p_0()
        .size(px(24.))
        .icon(Icon::new(IconName::Copy).size_3p5())
        .tooltip(tooltip)
        .on_click(move |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            push_gl_toast(GlToast::info(status_msg), window, cx);
            state.update(cx, |s, cx| s.set_status(status_msg, cx));
        })
}

fn render_tag_row(
    ix: usize,
    tag: &RepoTag,
    ctx: &TagRowCtx<'_>,
    cx: &Context<TagsView>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let name = tag.name.clone();
    let (name_click, name_copy, name_sha) = (name.clone(), name.clone(), name.clone());
    let (st_name, st_copy, st_sha, st_rel, st_msg_cp, st_rel_cp) = (
        ctx.state.clone(), ctx.state.clone(), ctx.state.clone(),
        ctx.state.clone(), ctx.state.clone(), ctx.state.clone(),
    );
    let sha_full = tag.commit.as_ref().map(|c| c.id.as_str()).filter(|s| !s.is_empty()).or(tag.target.as_deref());
    let pipe = match_ref_pipeline(&tag.name, sha_full, ctx.pipelines);
    let commit_line = tag.commit.as_ref().map(|c| {
        let short = c.display_short_id().to_string();
        let rel = c.timestamp().map(format_relative).unwrap_or_default();
        let tail = if rel.is_empty() { c.title.clone() } else { format!("{} · {rel}", c.title) };
        (short, tail)
    });
    let release_label = tag.release.as_ref().map(|r| {
        if r.tag_name.is_empty() { tag.name.clone() } else { r.tag_name.clone() }
    });
    let message_full = tag.message.as_deref().map(str::trim).filter(|m| !m.is_empty()).map(str::to_string);
    let release_notes_full = tag.release.as_ref()
        .and_then(|r| r.description.as_deref())
        .map(str::trim)
        .filter(|d| !d.is_empty() && message_full.as_deref() != Some(*d))
        .map(str::to_string);
    let md_ctx = ctx.md_ctx.clone();

    div()
        .id(SharedString::from(format!("tag-row-{ix}")))
        .w_full().px_4().py_2p5().border_b_1().border_color(theme.border.opacity(0.6))
        .hover(|s| s.bg(theme.list_hover.opacity(0.45)))
        .flex().flex_col().gap_1p5()
        .child(
            div().w_full().flex().items_start().justify_between().gap_4()
                .child(
                    div().flex_1().min_w_0().flex().flex_col().gap_1()
                        .child(
                            div().flex().items_center().gap_1p5().min_w_0()
                                .child(Icon::empty().path("icons/glab-tag.svg").size_3p5().text_color(theme.muted_foreground))
                                .child(
                                    div().id(SharedString::from(format!("tag-name-{ix}")))
                                        .cursor_pointer().text_sm().font_semibold().text_color(theme.foreground).truncate()
                                        .hover(|s| s.text_color(theme.link))
                                        .on_click(move |_, _, cx| st_name.update(cx, |s, cx| s.open_overview_ref(name_click.clone(), String::new(), cx)))
                                        .child(name).test_support(),
                                )
                                .child(Button::new(SharedString::from(format!("tag-copy-{ix}"))).ghost().p_0().size(px(22.)).icon(Icon::new(IconName::Copy).size_3())
                                    .tooltip("Copy tag name")
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(name_copy.clone()));
                                        st_copy.update(cx, |s, cx| s.set_status("Copied tag name", cx));
                                    }))
                                .children(tag.protected.then(|| {
                                    div().px_1p5().py(px(1.)).rounded_full().bg(theme.secondary).border_1().border_color(theme.border)
                                        .text_xs().text_color(theme.foreground).child("protected")
                                })),
                        )
                        .children(commit_line.map(|(short, tail)| {
                            div().flex().items_center().gap_1p5().min_w_0().text_xs().text_color(theme.muted_foreground)
                                .child(
                                    div().id(SharedString::from(format!("tag-sha-{ix}")))
                                        .cursor_pointer().flex_shrink_0().font_family(theme.mono_font_family.clone()).text_color(theme.link)
                                        .on_click(move |_, _, cx| st_sha.update(cx, |s, cx| s.open_commit_history(Some(name_sha.clone()), None, None, cx)))
                                        .child(short).test_support(),
                                )
                                .child("·").child(div().flex_1().min_w_0().truncate().child(tail))
                        }))
                        .children(release_label.map(|rel_name| {
                            let bright_fg = if theme.is_dark() { rgb(0xFFFFFF).into() } else { theme.foreground };
                            div().flex().items_center().gap_1p5().text_xs()
                                .child(Icon::empty().path("icons/glab-rocket.svg").size_3p5().text_color(bright_fg))
                                .child(div().font_medium().text_color(bright_fg).child("Release:"))
                                .child(
                                    div().id(SharedString::from(format!("tag-release-{ix}")))
                                        .cursor_pointer().text_color(theme.link).hover(|s| s.text_color(theme.link_hover))
                                        .on_click(move |_, _, cx| st_rel.update(cx, |s, cx| s.set_screen(Screen::Releases, cx)))
                                        .child(rel_name).test_support(),
                                )
                        })),
                )
                .child(render_tag_row_actions(ix, tag, pipe, ctx, cx)),
        )
        .children(message_full.map(|msg| {
            let cp = copy_note_button(
                format!("tag-msg-copy-{ix}"), "Copy tag message", "Copied tag message", msg.clone(), st_msg_cp,
            );
            div().id(SharedString::from(format!("tag-msg-{ix}")))
                .w_full().px_3().py_2().rounded_md().bg(theme.list_head.opacity(0.65))
                .border_1().border_color(theme.border).flex().items_start().justify_between().gap_2()
                .child(
                    div().flex_1().min_w_0().font_family(theme.mono_font_family.clone())
                        .text_xs().text_color(theme.foreground).child(msg),
                )
                .child(cp)
                .test_support()
        }))
        .children(release_notes_full.map(|notes| {
            let cp = copy_note_button(
                format!("tag-release-notes-copy-{ix}"), "Copy release notes", "Copied release notes", notes.clone(), st_rel_cp,
            );
            div().id(SharedString::from(format!("tag-release-notes-{ix}")))
                .w_full().px_3().py_2().rounded_md().bg(theme.list_head.opacity(0.65))
                .border_1().border_color(theme.border).flex().items_start().justify_between().gap_2()
                .child(
                    div().flex_1().min_w_0().text_xs().text_color(theme.foreground)
                        .child(safe_markdown(SharedString::from(format!("tag-release-md-{ix}")), notes, md_ctx)),
                )
                .child(cp)
                .test_support()
        }))
        .test_support()
}
