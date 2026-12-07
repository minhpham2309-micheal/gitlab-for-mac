use gpui_kit::{
    base::Align, div, px, Anchor, AnyElement, Context, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gitlab::{
    access_level_description, GitLab, MemberSortField, ProjectMember, ProjectPermissions, SortDir,
};

use super::super::super::pajamas::{
    animated_icons::{AnimatedIconProps, GlAnimatedSortIcon},
    components::{
        GlButton, GlButtonCategory, GlButtonGroup, GlButtonSize, GlButtonVariant, GlPopover,
    },
    dropdowns::{
        GlCollapsibleListbox, GlDisclosureDropdown, GlDisclosureDropdownGroup,
        GlDisclosureDropdownItem, GlDropdownWidth,
    },
    forms::{FormInputWidth, GlDatepicker},
    foundations::{BorderRadius, SpacingScale, TypeScale},
    search::GlFilteredSearch,
    tokens::ActivePajamasTokens as _,
};
use super::members::MembersView;
use super::members_editor::MemberEditField;
use super::members_invite_modal::InviteModalKind;
use super::members_model::{is_sole_direct_owner, members_web_url};
use super::open_gitlab_url_with_feedback;

pub fn render_members_header_actions(
    view: &MembersView, web_url: &str, client: Option<&GitLab>, can_manage: bool, cx: &mut Context<MembersView>,
) -> AnyElement {
    let mut actions = div().flex().items_center().gap(px(SpacingScale::S2));
    if can_manage {
        let (ent_g, ent_m) = (cx.entity().clone(), cx.entity().clone());
        actions = actions
            .child(GlButton::new("mem-invite-group").label("Invite a group").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                .on_click(move |_, w, cx| ent_g.update(cx, |v, cx| v.open_invite_modal(InviteModalKind::Group, w, cx))).render(cx))
            .child(GlButton::new("mem-invite-member").label("Invite members").variant(GlButtonVariant::Confirm).size(GlButtonSize::Small)
                .on_click(move |_, w, cx| ent_m.update(cx, |v, cx| v.open_invite_modal(InviteModalKind::Member, w, cx))).render(cx));
    }
    let ent_ref = cx.entity().clone();
    actions = actions.child(GlButton::new("mem-refresh").icon("retry").category(GlButtonCategory::Secondary).size(GlButtonSize::Small).loading(view.loading)
        .on_click(move |_, _, cx| ent_ref.update(cx, |v, cx| v.load_all(true, cx))).render(cx));
    if let (Some(web), Some(gl)) = (members_web_url(web_url), client) {
        let (origin, token, st_web) = (gl.origin().clone(), gl.auth().token.clone(), view.state.clone());
        actions = actions.child(GlButton::new("mem-open-web").icon("external-link").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
            .on_click(move |_, w, cx| open_gitlab_url_with_feedback(&web, &origin, &token, &st_web, w, cx)).render(cx));
    }
    actions.into_any_element()
}

pub fn render_members_toolbar(view: &MembersView, window: &mut Window, cx: &mut Context<MembersView>) -> AnyElement {
    let t = cx.pajamas();
    let (ent_fs, ent_sort, ent_open, ent_dir) =
        (cx.entity().clone(), cx.entity().clone(), cx.entity().clone(), cx.entity().clone());
    let search_bar = GlFilteredSearch::new("mem-filter", view.filter_state.clone(), view.filter_input.clone())
        .on_submit(move |_, _, cx| ent_fs.update(cx, |v, cx| { v.page = 1; v.clear_active_editor(); cx.notify(); }))
        .render(cx);
    let sort_items: Vec<GlDisclosureDropdownItem> = MemberSortField::ALL.iter().map(|&f| {
        let ent = ent_sort.clone();
        GlDisclosureDropdownItem::action(f.label(), f.label(), move |_, _, cx| {
            ent.update(cx, |v, cx| { v.sort_field = f; v.page = 1; cx.notify(); });
        })
    }).collect();
    let sort_dd = GlDisclosureDropdown::new("mem-sort-dd", view.sort_menu_open, view.sort_field.label())
        .width(GlDropdownWidth::Sm).align(Align::End).group(GlDisclosureDropdownGroup::new(sort_items))
        .on_open_change(move |o, _, cx| ent_open.update(cx, |v, cx| { v.sort_menu_open = o; cx.notify(); }))
        .render(window, cx);
    let dir_btn = div().id("mem-sort-dir").h(px(32.0)).px(px(SpacingScale::S3)).flex().items_center().justify_center()
        .border_l_1().border_color(t.border_default.hsla()).bg(t.bg_default.hsla()).cursor_pointer()
        .hover(|s| s.bg(t.bg_subtle.hsla()))
        .on_click(move |_, _, cx| ent_dir.update(cx, |v, cx| { v.sort_dir = v.sort_dir.toggle(); cx.notify(); }))
        .child(GlAnimatedSortIcon::new(AnimatedIconProps::new("mem-sort-ic", view.sort_dir == SortDir::Asc)).render(window, cx));
    div().py(px(SpacingScale::S3)).flex().items_center().gap(px(SpacingScale::S3))
        .child(div().flex_1().min_w_0().child(search_bar))
        .child(GlButtonGroup::new().child(sort_dd).child(dir_btn).render(cx)).into_any_element()
}

pub fn render_role_cell(
    ix: usize, m: &ProjectMember, editable: bool, view: &MembersView, window: &mut Window, cx: &mut Context<MembersView>,
) -> AnyElement {
    if editable
        && let Some(ed) = view.active_editor.as_ref().filter(|e| e.member_id == m.id && e.field == MemberEditField::Role)
        && let Some(role_st) = &ed.role_state
    {
        let (ent, uid, exp) = (cx.entity().clone(), m.id, m.expires_at.clone());
        return GlCollapsibleListbox::new(SharedString::from(format!("mem-role-ed-{uid}")), role_st.clone())
            .width(GlDropdownWidth::Sm)
            .on_select(move |vals, w, cx| {
                if let Some(lvl) = vals.first().and_then(|s| s.parse::<u32>().ok()) {
                    ent.update(cx, |v, cx| v.submit_member_update(uid, lvl, Some(exp.clone()), w, cx));
                }
            })
            .render(window, cx);
    }
    let t = cx.pajamas();
    let label = m.role_label();
    if editable {
        let (ent, m_clone) = (cx.entity().clone(), m.clone());
        return GlButton::new(SharedString::from(format!("mem-role-btn-{}", m.id)))
            .label(label).icon("chevron-down").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
            .on_click(move |_, _, cx| ent.update(cx, |v, cx| v.open_role_editor(&m_clone, cx)))
            .render(cx);
    }
    let desc = access_level_description(m.effective_access_level);
    let trig = div().px(px(SpacingScale::S2)).py(px(4.0)).rounded(BorderRadius::Md.px())
        .border_1().border_color(t.border_subtle.hsla()).bg(t.bg_subtle.hsla())
        .text_size(TypeScale::S200.px()).text_color(t.text_default.hsla()).cursor_pointer().child(label);
    GlPopover::new(SharedString::from(format!("mem-role-pop-{ix}"))).title(label).anchor(Anchor::BottomLeft)
        .trigger(trig).content(move |_, _, _| div().child(desc)).render(cx)
}

pub fn render_expiration_cell(
    m: &ProjectMember, editable: bool, view: &MembersView, cx: &mut Context<MembersView>,
) -> AnyElement {
    if editable
        && let Some(ed) = view.active_editor.as_ref().filter(|e| e.member_id == m.id && e.field == MemberEditField::Expiration)
        && let Some(dp_st) = &ed.date_state
    {
        return GlDatepicker::new(SharedString::from(format!("mem-exp-ed-{}", m.id)), dp_st.clone())
            .width(FormInputWidth::Full).disabled(ed.saving).render(cx);
    }
    let t = cx.pajamas();
    let text = m.expires_at.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Expiration date");
    if editable {
        let (ent, m_clone) = (cx.entity().clone(), m.clone());
        return div().id(SharedString::from(format!("mem-exp-btn-{}", m.id)))
            .px(px(SpacingScale::S2)).py(px(4.0)).rounded(BorderRadius::Md.px())
            .border_1().border_color(t.border_subtle.hsla()).cursor_pointer()
            .hover(move |s| s.bg(t.bg_subtle.hsla())).text_size(TypeScale::S200.px())
            .text_color(if m.expires_at.is_some() { t.text_default.hsla() } else { t.text_subtle.hsla() })
            .on_click(move |_, w, cx| ent.update(cx, |v, cx| v.open_expiration_editor(&m_clone, w, cx)))
            .child(text.to_string()).into_any_element();
    }
    div().text_size(TypeScale::S200.px()).text_color(if m.expires_at.is_some() { t.text_default.hsla() } else { t.text_subtle.hsla() })
        .child(text.to_string()).into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub fn render_actions_cell(
    m: &ProjectMember, is_me: bool, editable: bool, perms: ProjectPermissions,
    view: &MembersView, window: &mut Window, cx: &mut Context<MembersView>,
) -> AnyElement {
    if is_me && m.is_direct && perms.can_leave_project() && !is_sole_direct_owner(m, &view.members) {
        let (ent, m_clone) = (cx.entity().clone(), m.clone());
        return GlButton::new(SharedString::from(format!("mem-leave-{}", m.id)))
            .label("Leave").variant(GlButtonVariant::Danger).category(GlButtonCategory::Secondary)
            .size(GlButtonSize::Small)
            .on_click(move |_, w, cx| ent.update(cx, |v, cx| v.confirm_leave_project(m_clone.clone(), w, cx)))
            .render(cx);
    }
    if editable {
        let (uid, open, ent_rm, ent_open, m_clone) =
            (m.id, view.open_row_menu == Some(m.id), cx.entity().clone(), cx.entity().clone(), m.clone());
        let rm_item = GlDisclosureDropdownItem::action("remove", "Remove member", move |_, w, cx| {
            ent_rm.update(cx, |v, cx| v.confirm_remove_member(m_clone.clone(), w, cx));
        }).icon("remove").danger(true);
        return GlDisclosureDropdown::new(SharedString::from(format!("mem-act-{uid}")), open, "⋯")
            .width(GlDropdownWidth::Sm).align(Align::End)
            .group(GlDisclosureDropdownGroup::new(vec![rm_item]))
            .on_open_change(move |o, _, cx| ent_open.update(cx, |v, cx| {
                v.open_row_menu = o.then_some(uid);
                cx.notify();
            }))
            .render(window, cx);
    }
    div().into_any_element()
}
