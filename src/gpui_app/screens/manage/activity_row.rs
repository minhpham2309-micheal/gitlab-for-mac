use gpui_kit::{
    div, px, AnyElement, App, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _,
};

use crate::gitlab::{EventPushData, GitLab, Project, ProjectEvent};

use super::super::super::pajamas::{
    components::{GlAvatar, GlAvatarSize, GlLink, GlLinkVariant, GlTooltip},
    foundations::{BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale},
    tokens::ActivePajamasTokens as _,
};
use super::super::super::state::AppState;
use super::activity_model::{
    compare_url, event_action_phrase, event_author_display, event_icon_name, event_target_link,
    format_event_time, is_valid_sha, push_extra_commits_label, short_sha, ActivityTargetLink,
};
use super::open_gitlab_url_with_feedback;

pub fn render_activity_row(
    idx: usize,
    ev: &ProjectEvent,
    project: &Project,
    client: Option<&GitLab>,
    state: &Entity<AppState>,
    cx: &mut App,
) -> AnyElement {
    let t = cx.pajamas();
    let (author_name, author_user, avatar_url) = event_author_display(ev);
    let mut av = GlAvatar::new(author_name.clone()).size(GlAvatarSize::Px32);
    if let Some(url) = avatar_url { av = av.url(url); }
    let avatar_el = av.render(client, cx);
    let (rel_time, exact_time) = format_event_time(ev.created_at.as_deref());
    let target_el = event_target_link(ev).map(|l| render_target_link(idx, l, project.id, state, cx));

    let header = div().w_full().flex().items_center().justify_between().gap(px(SpacingScale::S3))
        .child(div().flex().items_center().gap(px(SpacingScale::S2)).min_w_0()
            .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_strong.hsla()).child(author_name))
            .child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(format!("@{author_user}"))))
        .children((!rel_time.is_empty()).then(|| {
            let tip: SharedString = exact_time.into();
            div().id(SharedString::from(format!("act-time-{idx}"))).flex_shrink_0()
                .text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla())
                .tooltip(move |w, cx| GlTooltip::new(tip.clone()).build(w, cx)).child(rel_time)
        }));

    let action_line = div().flex().items_center().flex_wrap().gap(px(SpacingScale::S2))
        .text_size(TypeScale::S200.px()).text_color(t.text_default.hsla())
        .child(GlIcon::new(event_icon_name(ev)).size(GlIconSize::Px14).color(t.icon_subtle.hsla()).build(cx))
        .child(event_action_phrase(ev))
        .children(target_el);

    let push_block = ev.push_data.as_ref().and_then(|pd| render_push_summary(idx, pd, project, client, state, cx));
    let note_snippet = ev.note.as_ref().and_then(|n| n.body.as_deref()).map(str::trim).filter(|s| !s.is_empty()).map(|body| {
        let preview: String = body.lines().next().unwrap_or("").chars().take(140).collect();
        div().mt(px(SpacingScale::S1)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
            .rounded(BorderRadius::Md.px()).bg(t.bg_subtle.hsla())
            .text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(preview)
    });

    div().id(SharedString::from(format!("act-row-{}", ev.id))).w_full().px(px(SpacingScale::S4)).py(px(SpacingScale::S3))
        .border_b_1().border_color(t.border_subtle.hsla()).flex().items_start().gap(px(SpacingScale::S3))
        .child(div().pt(px(2.0)).flex_shrink_0().child(avatar_el))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(SpacingScale::S1))
            .child(header).child(action_line).children(push_block).children(note_snippet))
        .test_support().into_any_element()
}

fn render_target_link(idx: usize, link: ActivityTargetLink, project_id: u64, state: &Entity<AppState>, cx: &App) -> AnyElement {
    let t = cx.pajamas();
    match link {
        ActivityTargetLink::BranchOrTag { git_ref, deleted: true } => div()
            .px(px(6.0)).py(px(1.0)).rounded(BorderRadius::Sm.px()).bg(t.bg_subtle.hsla())
            .text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(git_ref).into_any_element(),
        ActivityTargetLink::BranchOrTag { git_ref, deleted: false } => {
            let (st, r) = (state.clone(), git_ref.clone());
            GlLink::new(SharedString::from(format!("act-ref-{idx}")), git_ref).variant(GlLinkVariant::Inline)
                .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_overview_ref(r.clone(), String::new(), cx))).render(cx)
        }
        ActivityTargetLink::MergeRequest { iid, label } => {
            let st = state.clone();
            GlLink::new(SharedString::from(format!("act-mr-{idx}")), label).variant(GlLinkVariant::Inline)
                .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_mr(project_id, iid, cx))).render(cx)
        }
        ActivityTargetLink::Issue { iid, label } => {
            let st = state.clone();
            GlLink::new(SharedString::from(format!("act-iss-{idx}")), label).variant(GlLinkVariant::Inline)
                .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_issue(project_id, iid, cx))).render(cx)
        }
        ActivityTargetLink::Plain(text) => div().font_weight(FontWeightToken::Medium.weight())
            .text_color(t.text_strong.hsla()).child(text).into_any_element(),
    }
}

fn render_push_summary(
    idx: usize, pd: &EventPushData, project: &Project, client: Option<&GitLab>, state: &Entity<AppState>, cx: &App,
) -> Option<AnyElement> {
    let sha = pd.commit_to.as_deref().filter(|s| is_valid_sha(s));
    let title = pd.commit_title.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if sha.is_none() && title.is_none() { return None; }
    let t = cx.pajamas();
    let mut box_el = div().mt(px(SpacingScale::S1)).pl(px(SpacingScale::S3))
        .border_l_2().border_color(t.border_default.hsla()).flex().flex_col().gap(px(4.0)).text_size(TypeScale::S200.px());

    let mut line = div().flex().items_center().gap(px(SpacingScale::S2)).min_w_0();
    if let Some(full_sha) = sha {
        let (st, ref_name, sha_owned) = (state.clone(), pd.git_ref.clone().filter(|s| !s.is_empty()), full_sha.to_string());
        line = line.child(
            GlLink::new(SharedString::from(format!("act-sha-{idx}")), short_sha(full_sha).to_string()).variant(GlLinkVariant::Inline)
                .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_commit_history(ref_name.clone(), None, Some(sha_owned.clone()), cx)))
                .render(cx),
        );
    }
    if let Some(msg) = title {
        line = line.child(div().text_color(t.text_default.hsla()).truncate().child(msg.to_string()));
    }
    box_el = box_el.child(line);

    let extra = push_extra_commits_label(pd);
    let cmp = pd.commit_from.as_deref().zip(pd.commit_to.as_deref()).and_then(|(f, to)| {
        compare_url(&project.web_url, f, to).map(|u| (u, format!("Compare {}...{}", short_sha(f), short_sha(to))))
    });
    if extra.is_some() || cmp.is_some() {
        let mut foot = div().flex().items_center().gap(px(SpacingScale::S3)).text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla());
        if let Some(more) = extra { foot = foot.child(more); }
        if let Some((url, lbl)) = cmp && let Some(gl) = client {
            let (origin, token, st_cmp) = (gl.origin().clone(), gl.auth().token.clone(), state.clone());
            foot = foot.child(
                GlLink::new(SharedString::from(format!("act-cmp-{idx}")), lbl).variant(GlLinkVariant::Inline)
                    .on_activate(move |_, w, cx| open_gitlab_url_with_feedback(&url, &origin, &token, &st_cmp, w, cx)).render(cx),
            );
        }
        box_el = box_el.child(foot);
    }
    Some(box_el.into_any_element())
}
