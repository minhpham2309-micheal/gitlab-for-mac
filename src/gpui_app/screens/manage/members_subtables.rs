use gpui_kit::{
    div, px, AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, TestSupportExt as _,
};

use crate::gitlab::{access_level_label, AccessRequest, GitLab, SharedGroup};

use super::super::super::pajamas::{
    components::{
        GlAvatar, GlAvatarSize, GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize,
        GlButtonVariant, GlEmptyState, GlEmptyStateMode, GlLink, GlLinkVariant,
    },
    foundations::{FontWeightToken, SpacingScale, TypeScale},
    table::{GlTableAlign, GlTableColors, GlTableColumn},
    tokens::ActivePajamasTokens as _,
};
use super::members::MembersView;
use super::members_model::format_member_date;
use super::members_table::{col_box, table_frame};

pub fn render_groups_subtable(
    view: &MembersView,
    groups: &[SharedGroup],
    can_manage: bool,
    cx: &Context<MembersView>,
) -> AnyElement {
    if groups.is_empty() {
        return GlEmptyState::new("mem-groups-empty", "No shared groups")
            .description("Groups invited to collaborate on this project will appear here.")
            .illustration("empty-state/empty-friends-md")
            .mode(GlEmptyStateMode::Full)
            .render(cx);
    }
    let c = GlTableColors::resolve(cx.pajamas_is_dark());
    let t = cx.pajamas();
    let cols = [
        GlTableColumn::new("group", "Group"),
        GlTableColumn::new("role", "Max role").width_px(150.0),
        GlTableColumn::new("exp", "Expiration").width_px(150.0),
        GlTableColumn::new("act", "Actions").width_px(110.0).align(GlTableAlign::Right),
    ];

    let mut table = table_frame("members-groups-table", &cols, &c, t.bg_default.hsla());

    for (ix, g) in groups.iter().enumerate() {
        let (st, path) = (view.state.clone(), g.group_full_path.clone());
        let grp_cell = div().flex().flex_col().gap(px(2.0)).min_w_0()
            .child(GlLink::new(SharedString::from(format!("shg-link-{ix}")), g.group_name.clone()).variant(GlLinkVariant::Inline)
                .on_activate(move |_, _, cx| st.update(cx, |s, cx| s.open_group(Some(path.clone()), cx))).render(cx))
            .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).truncate().child(g.group_full_path.clone()));
        let role_cell = GlBadge::new(SharedString::from(format!("shg-role-{ix}")))
            .label(access_level_label(g.group_access_level)).variant(GlBadgeVariant::Neutral).render(cx);
        let exp = g.expires_at.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("—");
        let rm_btn = can_manage.then(|| {
            let (ent, grp) = (cx.entity().clone(), g.clone());
            GlButton::new(SharedString::from(format!("shg-rm-{}", g.group_id)))
                .label("Remove").variant(GlButtonVariant::Danger).category(GlButtonCategory::Secondary)
                .size(GlButtonSize::Small)
                .on_click(move |_, w, cx| ent.update(cx, |v, cx| v.confirm_unshare_group(grp.clone(), w, cx)))
                .render(cx)
        });

        table = table.child(
            div().id(SharedString::from(format!("shg-row-{}", g.group_id)))
                .w_full().flex().items_center().px(px(SpacingScale::S3)).py(px(SpacingScale::S3))
                .border_b_1().border_color(c.border).hover(move |s| s.bg(c.row_hover_bg))
                .child(col_box(&cols[0], div().px(px(SpacingScale::S2)).flex().items_center()).child(grp_cell))
                .child(col_box(&cols[1], div().px(px(SpacingScale::S2)).flex().items_center()).child(role_cell))
                .child(col_box(&cols[2], div().px(px(SpacingScale::S2)).flex().items_center().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())).child(exp.to_string()))
                .child(col_box(&cols[3], div().px(px(SpacingScale::S2)).flex().items_center()).children(rm_btn))
                .test_support(),
        );
    }
    table.test_support().into_any_element()
}

pub fn render_access_requests_subtable(
    reqs: &[AccessRequest],
    client: Option<&GitLab>,
    can_manage: bool,
    cx: &mut Context<MembersView>,
) -> AnyElement {
    if reqs.is_empty() {
        return GlEmptyState::new("mem-reqs-empty", "No pending access requests")
            .description("Users who request membership to this project will appear here.")
            .illustration("empty-state/empty-friends-md")
            .mode(GlEmptyStateMode::Full)
            .render(cx);
    }
    let c = GlTableColors::resolve(cx.pajamas_is_dark());
    let t = cx.pajamas();
    let cols = [
        GlTableColumn::new("account", "Account"),
        GlTableColumn::new("requested", "Requested").width_px(180.0),
        GlTableColumn::new("act", "Actions").width_px(180.0).align(GlTableAlign::Right),
    ];
    let mut table = table_frame("members-reqs-table", &cols, &c, t.bg_default.hsla());

    for r in reqs {
        let mut av = GlAvatar::new(r.name.clone()).size(GlAvatarSize::Px32);
        if let Some(u) = &r.avatar_url { av = av.url(u.clone()); }
        let av_el = av.render(client, cx);
        let acc = div().flex().items_center().gap(px(SpacingScale::S3)).min_w_0()
            .child(div().flex_shrink_0().child(av_el))
            .child(div().flex().flex_col().min_w_0()
                .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_strong.hsla()).truncate().child(r.name.clone()))
                .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).truncate().child(format!("@{}", r.username))));
        let act_cell = if can_manage {
            let (ent_a, ent_d, req_a, req_d) = (cx.entity().clone(), cx.entity().clone(), r.clone(), r.clone());
            div().flex().items_center().gap(px(SpacingScale::S2))
                .child(GlButton::new(SharedString::from(format!("req-ok-{}", r.id))).label("Approve")
                    .variant(GlButtonVariant::Confirm).size(GlButtonSize::Small)
                    .on_click(move |_, w, cx| ent_a.update(cx, |v, cx| v.approve_request(req_a.clone(), w, cx))).render(cx))
                .child(GlButton::new(SharedString::from(format!("req-no-{}", r.id))).label("Deny")
                    .variant(GlButtonVariant::Danger).category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                    .on_click(move |_, w, cx| ent_d.update(cx, |v, cx| v.confirm_deny_request(req_d.clone(), w, cx))).render(cx))
                .into_any_element()
        } else {
            div().into_any_element()
        };
        table = table.child(
            div().id(SharedString::from(format!("req-row-{}", r.id)))
                .w_full().flex().items_center().px(px(SpacingScale::S3)).py(px(SpacingScale::S3))
                .border_b_1().border_color(c.border).hover(move |s| s.bg(c.row_hover_bg))
                .child(col_box(&cols[0], div().px(px(SpacingScale::S2)).flex().items_center()).child(acc))
                .child(col_box(&cols[1], div().px(px(SpacingScale::S2)).flex().items_center().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())).child(format_member_date(r.requested_at.as_deref())))
                .child(col_box(&cols[2], div().px(px(SpacingScale::S2)).flex().items_center()).child(act_cell))
                .test_support(),
        );
    }
    table.test_support().into_any_element()
}
