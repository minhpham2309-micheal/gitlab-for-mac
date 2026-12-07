use gpui_kit::{
    div, px, AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::gitlab::{GitLab, MemberOrigin, ProjectMember, ProjectPermissions};

use super::super::super::pajamas::{
    components::{
        GlAvatar, GlAvatarSize, GlBadge, GlBadgeVariant, GlLink, GlLinkVariant, GlTooltip,
    },
    foundations::{FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale},
    table::{GlTableAlign, GlTableColumn},
    tokens::{ActivePajamasTokens as _, PajamasTokens},
};
use super::members::MembersView;
use super::members_cells::{render_actions_cell, render_expiration_cell, render_role_cell};
use super::members_model::{can_edit_direct_member, format_member_date, status_emoji_display};

fn columns() -> [GlTableColumn; 6] {
    [
        GlTableColumn::new("account", "Account"),
        GlTableColumn::new("source", "Source").width_px(156.0),
        GlTableColumn::new("role", "Role").width_px(138.0),
        GlTableColumn::new("expiration", "Expiration").width_px(142.0),
        GlTableColumn::new("activity", "Activity").width_px(136.0),
        GlTableColumn::new("actions", "").width_px(72.0).align(GlTableAlign::Right),
    ]
}

pub(super) fn col_box(col: &GlTableColumn, el: gpui_kit::Div) -> gpui_kit::Div {
    let el = match col.width_px {
        Some(w) => el.w(px(w)).flex_shrink_0(),
        None => el.flex_1().min_w(px(210.0)),
    };
    match col.align {
        GlTableAlign::Left => el.justify_start(),
        GlTableAlign::Center => el.justify_center(),
        GlTableAlign::Right => el.justify_end(),
    }
}

pub(super) fn table_frame(
    id: &'static str,
    cols: &[GlTableColumn],
    t: &PajamasTokens,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let mut hdr = div()
        .w_full().flex().items_center().py(px(SpacingScale::S4))
        .border_b_1().border_color(t.border_default.hsla());
    for (i, col) in cols.iter().enumerate() {
        let cell = if i == 0 {
            div().pr(px(SpacingScale::S3))
        } else if i + 1 == cols.len() {
            div().pl(px(SpacingScale::S3))
        } else {
            div().px(px(SpacingScale::S3))
        };
        hdr = hdr.child(col_box(
            col,
            cell.text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Semibold.weight())
                .text_color(t.text_strong.hsla()).flex().items_center().child(col.label.clone()),
        ));
    }
    div().id(id).w_full().flex().flex_col().bg(t.bg_default.hsla()).child(hdr)
}

pub fn render_members_table(
    view: &MembersView, rows: &[ProjectMember], client: Option<&GitLab>,
    current_user_id: Option<u64>, perms: ProjectPermissions, window: &mut Window,
    cx: &mut Context<MembersView>,
) -> AnyElement {
    let t = cx.pajamas();
    let cols = columns();
    let mut table = table_frame("members-table", &cols, t);

    for (ix, m) in rows.iter().enumerate() {
        let is_me = current_user_id == Some(m.id);
        let editable = can_edit_direct_member(m, &view.members, perms.can_manage_members(), perms.access_level, current_user_id);
        let account = render_account_cell(ix, m, is_me, client, cx);
        let source = render_source_cell(ix, m, view, cx);
        let role = render_role_cell(ix, m, editable, view, window, cx);
        let expiration = render_expiration_cell(m, editable, view, cx);
        let activity = render_activity_cell(ix, m, cx);
        let actions = render_actions_cell(m, is_me, editable, perms, view, window, cx);

        table = table.child(
            div().id(SharedString::from(format!("mem-row-{}", m.id)))
                .w_full().flex().items_center().py(px(14.0))
                .border_b_1().border_color(t.border_subtle.hsla()).hover(move |s| s.bg(t.bg_subtle.hsla()))
                .child(col_box(&cols[0], div().pr(px(SpacingScale::S3)).flex().items_center()).child(account))
                .child(col_box(&cols[1], div().px(px(SpacingScale::S3)).flex().items_center()).child(source))
                .child(col_box(&cols[2], div().px(px(SpacingScale::S3)).flex().items_center()).child(role))
                .child(col_box(&cols[3], div().px(px(SpacingScale::S3)).flex().items_center()).child(expiration))
                .child(col_box(&cols[4], div().px(px(SpacingScale::S3)).flex().items_center()).child(activity))
                .child(col_box(&cols[5], div().pl(px(SpacingScale::S3)).flex().items_center()).child(actions))
                .test_support(),
        );
    }
    div().id("mem-table-xscroll").w_full().overflow_x_scroll()
        .child(div().w_full().min_w(px(854.0)).child(table.test_support()))
        .into_any_element()
}

fn render_account_cell(ix: usize, m: &ProjectMember, is_me: bool, client: Option<&GitLab>, cx: &mut Context<MembersView>) -> AnyElement {
    let t = cx.pajamas();
    let mut av = GlAvatar::new(m.name.clone()).size(GlAvatarSize::Px48);
    if let Some(u) = &m.avatar_url { av = av.url(u.clone()); }
    let av_el = av.render(client, cx);
    let mut top = div().flex().items_center().flex_wrap().gap(px(SpacingScale::S2_5)).min_w_0()
        .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_strong.hsla()).truncate().child(m.name.clone()));
    if let Some(em) = status_emoji_display(m.status_emoji.as_deref()) {
        let mut em_el = div().id(SharedString::from(format!("mem-st-{ix}"))).text_size(TypeScale::S200.px()).child(em);
        if let Some(msg) = m.status_message.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let tip: SharedString = msg.to_string().into();
            em_el = em_el.tooltip(move |w, cx| GlTooltip::new(tip.clone()).build(w, cx));
        }
        top = top.child(em_el);
    }
    if is_me { top = top.child(GlBadge::new(SharedString::from(format!("mem-me-{ix}"))).label("It's you").variant(GlBadgeVariant::Success).render(cx)); }
    if m.is_blocked() { top = top.child(GlBadge::new(SharedString::from(format!("mem-blk-{ix}"))).label("Blocked").variant(GlBadgeVariant::Danger).render(cx)); }
    if m.bot { top = top.child(GlBadge::new(SharedString::from(format!("mem-bot-{ix}"))).label("Bot").variant(GlBadgeVariant::Neutral).render(cx)); }
    div().w_full().flex().items_center().gap(px(SpacingScale::S4)).min_w_0()
        .child(div().flex_shrink_0().child(av_el))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).child(top)
            .child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).truncate().child(format!("@{}", m.username))))
        .into_any_element()
}

fn render_source_cell(ix: usize, m: &ProjectMember, view: &MembersView, cx: &Context<MembersView>) -> AnyElement {
    let t = cx.pajamas();
    match &m.origin {
        MemberOrigin::Direct => {
            let mut col = div().w_full().flex().flex_col().gap(px(2.0)).min_w_0()
                .child(div().text_size(TypeScale::S300.px()).text_color(t.text_default.hsla()).child("Direct member"));
            if let Some(by) = &m.created_by {
                col = col.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).truncate().child(format!("by @{by}")));
            }
            col.into_any_element()
        }
        MemberOrigin::Inherited { group_full_path, .. } | MemberOrigin::InvitedGroup { group_full_path, .. } => {
            let prefix = if matches!(m.origin, MemberOrigin::InvitedGroup { .. }) { "Invited from" } else { "Inherited from" };
            let (st, path) = (view.state.clone(), group_full_path.clone());
            div().w_full().flex().flex_col().gap(px(2.0)).min_w_0().overflow_hidden()
                .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(prefix))
                .child(div().w_full().overflow_hidden().text_size(TypeScale::S200.px()).child(
                    GlLink::new(SharedString::from(format!("mem-grp-{ix}")), group_full_path.clone()).variant(GlLinkVariant::Inline)
                        .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_group(Some(path.clone()), cx))).render(cx),
                ))
                .into_any_element()
        }
        MemberOrigin::Unknown => div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child("Project member").into_any_element(),
    }
}

fn render_activity_cell(ix: usize, m: &ProjectMember, cx: &Context<MembersView>) -> AnyElement {
    let t = cx.pajamas();
    // Exact upstream GitLab `member_activity.vue`: icon + date only, label in tooltip.
    let entries: [(&'static str, &'static str, Option<&str>); 3] = [
        ("assignee", "User created", m.user_created_at.as_deref()),
        ("check", "Access granted", m.access_granted_at.as_deref()),
        ("hourglass", "Last activity", m.last_activity_on.as_deref()),
    ];
    let mut col = div().flex().flex_col().gap(px(SpacingScale::S2)).min_w_0();
    let mut any = false;
    for (k, (icon, tip_text, raw)) in entries.into_iter().enumerate() {
        let Some(iso) = raw.map(str::trim).filter(|s| !s.is_empty()) else { continue; };
        any = true;
        let date = format_member_date(Some(iso));
        let tip: SharedString = format!("{tip_text}: {date}").into();
        col = col.child(
            div().id(SharedString::from(format!("mem-act-{ix}-{k}"))).flex().items_center().gap(px(SpacingScale::S3))
                .text_size(TypeScale::S200.px()).text_color(t.text_default.hsla())
                .tooltip(move |w, cx| GlTooltip::new(tip.clone()).build(w, cx))
                .child(GlIcon::new(icon).size(GlIconSize::Px14).color(t.icon_subtle.hsla()).build(cx))
                .child(div().truncate().child(date)),
        );
    }
    if !any {
        return div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child("—").into_any_element();
    }
    col.into_any_element()
}
