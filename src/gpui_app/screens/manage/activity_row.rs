use gpui_kit::{
    div, px, AnyElement, App, Entity, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _,
};

use crate::gitlab::{EventPushData, GitLab, Project, ProjectEvent};

use super::super::super::fonts::GITLAB_MONO_FONT;
use super::super::super::pajamas::{
    components::{GlAvatar, GlAvatarSize, GlLink, GlLinkVariant, GlTooltip},
    foundations::{FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale},
    tokens::{ActivePajamasTokens as _, PajamasTokens},
};
use super::super::super::state::AppState;
use super::activity_model::{
    compare_url, event_action_phrase, event_author_display, event_icon, event_target_link,
    format_event_time, is_valid_sha, push_extra_commits_label, short_sha, ActivityIconTone,
    ActivityTargetLink,
};
use super::open_gitlab_url_with_feedback;

fn tone_color(tone: ActivityIconTone, t: &PajamasTokens) -> Hsla {
    match tone {
        ActivityIconTone::Neutral => t.icon_subtle.hsla(),
        ActivityIconTone::Success => t.status_success_icon.hsla(),
        ActivityIconTone::Info => t.status_info_icon.hsla(),
        ActivityIconTone::Danger => t.status_danger_icon.hsla(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_activity_row(
    idx: usize,
    is_last: bool,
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
    let target_els = event_target_link(ev)
        .map(|link| render_target_inline(idx, link, project.id, state, cx))
        .unwrap_or_default();
    let (icon_name, icon_tone) = event_icon(ev);

    let header = div().w_full().flex().items_center().justify_between().gap(px(SpacingScale::S3))
        .child(div().flex().items_center().gap(px(SpacingScale::S2)).min_w_0()
            .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight()).text_color(t.text_default.hsla()).truncate().child(author_name))
            .child(div().text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).truncate().child(format!("@{author_user}"))))
        .children((!rel_time.is_empty()).then(|| {
            let tip: SharedString = exact_time.into();
            div().id(SharedString::from(format!("act-time-{idx}"))).flex_shrink_0()
                .text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())
                .tooltip(move |w, cx| GlTooltip::new(tip.clone()).build(w, cx)).child(rel_time)
        }));

    let action_line = div().flex().items_center().flex_wrap().gap(px(SpacingScale::S2))
        .text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla())
        .child(GlIcon::new(icon_name).size(GlIconSize::Px14).color(tone_color(icon_tone, t)).build(cx))
        .child(event_action_phrase(ev))
        .children(target_els);

    let push_block = ev.push_data.as_ref().and_then(|pd| render_push_summary(idx, pd, project, client, state, cx));
    let note_snippet = ev.note.as_ref().and_then(|n| n.body.as_deref()).map(str::trim).filter(|s| !s.is_empty()).map(|body| {
        let preview: String = body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(150).collect();
        div().mt(px(SpacingScale::S2)).text_size(TypeScale::S300.px()).text_color(t.text_default.hsla()).child(preview)
    });

    // Upstream GitLab `.project-activity-item`: 32px avatar + centered 2px vertical connector to next avatar.
    let timeline_col = div().w(px(32.0)).flex_shrink_0().flex().flex_col().items_center()
        .child(div().flex_shrink_0().child(avatar_el))
        .children((!is_last).then(|| div().w(px(2.0)).flex_1().min_h(px(12.0)).mt(px(4.0)).mb(px(4.0)).bg(t.bg_strong.hsla())));

    let content_col = div().flex_1().min_w_0().pb(px(if is_last { SpacingScale::S4 } else { SpacingScale::S5 }))
        .flex().flex_col().gap(px(SpacingScale::S1))
        .child(header).child(action_line).children(push_block).children(note_snippet);

    div().id(SharedString::from(format!("act-row-{idx}-{}", ev.id)))
        .w_full().flex().items_stretch().gap(px(SpacingScale::S3))
        .child(timeline_col).child(content_col)
        .test_support().into_any_element()
}

fn render_target_inline(
    idx: usize, link: ActivityTargetLink, project_id: u64, state: &Entity<AppState>, cx: &App,
) -> Vec<AnyElement> {
    let t = cx.pajamas();
    match link {
        ActivityTargetLink::BranchOrTag { git_ref, deleted: true } => vec![
            div().font_family(GITLAB_MONO_FONT).text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())
                .child(git_ref).into_any_element(),
        ],
        ActivityTargetLink::BranchOrTag { git_ref, deleted: false } => {
            let (st, r) = (state.clone(), git_ref.clone());
            vec![div().font_family(GITLAB_MONO_FONT).text_size(TypeScale::S200.px())
                .child(GlLink::new(SharedString::from(format!("act-ref-{idx}")), git_ref).variant(GlLinkVariant::Inline)
                    .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_overview_ref(r.clone(), String::new(), cx))).render(cx))
                .into_any_element()]
        }
        ActivityTargetLink::MergeRequest { iid, ref_label, title } => {
            let st = state.clone();
            let mut out = vec![
                GlLink::new(SharedString::from(format!("act-mr-{idx}")), ref_label).variant(GlLinkVariant::Inline)
                    .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_mr(project_id, iid, cx))).render(cx),
            ];
            if let Some(ttl) = title {
                out.push(div().text_color(t.text_subtle.hsla()).truncate().child(format!("\"{ttl}\"")).into_any_element());
            }
            out
        }
        ActivityTargetLink::Issue { iid, ref_label, title } => {
            let st = state.clone();
            let mut out = vec![
                GlLink::new(SharedString::from(format!("act-iss-{idx}")), ref_label).variant(GlLinkVariant::Inline)
                    .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_issue(project_id, iid, cx))).render(cx),
            ];
            if let Some(ttl) = title {
                out.push(div().text_color(t.text_subtle.hsla()).truncate().child(format!("\"{ttl}\"")).into_any_element());
            }
            out
        }
        ActivityTargetLink::Plain(text) => vec![
            div().text_color(t.text_default.hsla()).truncate().child(format!("\"{text}\"")).into_any_element(),
        ],
    }
}

fn render_push_summary(
    idx: usize, pd: &EventPushData, project: &Project, client: Option<&GitLab>, state: &Entity<AppState>, cx: &App,
) -> Option<AnyElement> {
    let sha = pd.commit_to.as_deref().filter(|s| is_valid_sha(s));
    let title = pd.commit_title.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if sha.is_none() && title.is_none() { return None; }
    let t = cx.pajamas();
    let mut box_el = div().mt(px(SpacingScale::S2)).flex().flex_col().gap(px(SpacingScale::S1));

    let mut line = div().flex().items_center().gap(px(SpacingScale::S2)).min_w_0();
    if let Some(full_sha) = sha {
        let (st, ref_name, sha_owned) = (state.clone(), pd.git_ref.clone().filter(|s| !s.is_empty()), full_sha.to_string());
        line = line.child(div().flex_shrink_0().font_family(GITLAB_MONO_FONT).text_size(TypeScale::S200.px()).child(
            GlLink::new(SharedString::from(format!("act-sha-{idx}")), short_sha(full_sha).to_string()).variant(GlLinkVariant::Inline)
                .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_commit_history(ref_name.clone(), None, Some(sha_owned.clone()), cx)))
                .render(cx),
        ));
        if title.is_some() {
            line = line.child(div().text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).child("·"));
        }
    }
    if let Some(msg) = title {
        line = line.child(div().text_size(TypeScale::S300.px()).text_color(t.text_default.hsla()).truncate().child(msg.to_string()));
    }
    box_el = box_el.child(line);

    let extra = push_extra_commits_label(pd);
    let cmp = pd.commit_from.as_deref().zip(pd.commit_to.as_deref()).and_then(|(f, to)| {
        compare_url(&project.web_url, f, to).map(|u| (u, format!("{}...{}", short_sha(f), short_sha(to))))
    });
    if extra.is_some() || cmp.is_some() {
        let mut foot = div().flex().items_center().flex_wrap().gap(px(SpacingScale::S2))
            .text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla());
        if let Some(more) = extra { foot = foot.child(more); }
        if let Some((url, range)) = cmp && let Some(gl) = client {
            let (origin, token, st_cmp) = (gl.origin().clone(), gl.auth().token.clone(), state.clone());
            foot = foot.child(
                GlLink::new(SharedString::from(format!("act-cmp-{idx}")), format!("Compare {range}")).variant(GlLinkVariant::Inline)
                    .on_activate(move |_, w, cx| open_gitlab_url_with_feedback(&url, &origin, &token, &st_cmp, w, cx)).render(cx),
            );
        }
        box_el = box_el.child(foot);
    }
    Some(box_el.into_any_element())
}
