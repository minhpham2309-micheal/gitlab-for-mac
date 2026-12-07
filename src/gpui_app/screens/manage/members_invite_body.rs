use gpui_kit::{
    component::{date_picker::DatePickerState, input::InputState},
    div, prelude::FluentBuilder as _, px, AnyElement, App, Entity, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Task, Window,
};

use crate::gitlab::{Group, User};

use super::super::super::pajamas::{
    components::{GlAlert, GlAlertVariant, GlAvatar, GlAvatarSize, GlBadge, GlBadgeVariant},
    dropdowns::{GlCollapsibleListbox, GlDropdownWidth, GlListboxState},
    forms::{FormInputWidth, GlDatepicker},
    foundations::{BorderRadius, FontWeightToken, SpacingScale, TypeScale},
    search::GlSearchBoxByType,
    tokens::ActivePajamasTokens as _,
};
use super::members::MembersView;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteModalKind {
    Member,
    Group,
}

pub struct InviteModalState {
    pub kind: InviteModalKind,
    pub modal_gen: u64,
    pub host: String,
    pub project_path: String,
    pub project_id: u64,
    pub host_epoch: u64,
    pub project_epoch: u64,
    pub search_input: Entity<InputState>,
    pub role_state: Entity<GlListboxState>,
    pub date_state: Entity<DatePickerState>,
    pub user_results: Vec<User>,
    pub selected_user: Option<User>,
    pub group_results: Vec<Group>,
    pub selected_group: Option<Group>,
    pub searching: bool,
    pub submitting: bool,
    pub error: Option<String>,
    pub search_task: Option<Task<()>>,
    pub submit_task: Option<Task<()>>,
    pub _subs: Vec<Subscription>,
}

pub fn render_invite_modal_body(view_ent: &Entity<MembersView>, window: &mut Window, cx: &mut App) -> AnyElement {
    let t = cx.pajamas();
    let (client, snap) = {
        let v = view_ent.read(cx);
        let client = v.state.read(cx).gitlab.clone();
        let Some(m) = v.invite_modal.as_ref() else { return div().into_any_element(); };
        (client, (
            m.kind, m.modal_gen, m.host.clone(), m.project_path.clone(), m.search_input.clone(),
            m.role_state.clone(), m.date_state.clone(), m.user_results.clone(),
            m.selected_user.clone(), m.group_results.clone(), m.selected_group.clone(),
            m.searching, m.submitting, m.error.clone(),
        ))
    };
    let (kind, modal_gen, host, project_path, search_input, role_state, date_state,
        user_results, selected_user, group_results, selected_group, searching, submitting, error) = snap;

    let mut col = div().flex().flex_col().gap(px(SpacingScale::S3))
        .child(div().p(px(SpacingScale::S3)).rounded(BorderRadius::Md.px()).bg(t.bg_subtle.hsla())
            .border_1().border_color(t.border_subtle.hsla()).flex().flex_col().gap(px(4.0))
            .text_size(TypeScale::S200.px()).child(format!("Host: {host}")).child(format!("Project: {project_path}")));
    if let Some(err) = error {
        col = col.child(GlAlert::new("inv-err", err).variant(GlAlertVariant::Danger).dismissible(false).render(window, cx));
    }
    let ent_clr = view_ent.clone();
    col = col
        .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_strong.hsla())
            .child(if kind == InviteModalKind::Member { "Username or name" } else { "Select a group" }))
        .child(GlSearchBoxByType::new("inv-search", search_input).loading(searching).disabled(submitting)
            .on_clear(move |_, _, cx| ent_clr.update(cx, |v, cx| v.trigger_invite_search(modal_gen, cx))).render(cx));

    let mut list = div().id("inv-results").max_h(px(160.0)).overflow_y_scroll().rounded(BorderRadius::Md.px())
        .border_1().border_color(t.border_subtle.hsla()).bg(t.bg_default.hsla()).flex().flex_col();
    match kind {
        InviteModalKind::Member => {
            if user_results.is_empty() {
                list = list.child(div().p(px(SpacingScale::S3)).text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())
                    .child(if searching { "Searching users…" } else { "No matching users" }));
            }
            for user in user_results {
                let is_sel = selected_user.as_ref().is_some_and(|u| u.id == user.id);
                let mut av = GlAvatar::new(user.name.clone()).size(GlAvatarSize::Px24);
                if let Some(u) = &user.avatar_url { av = av.url(u.clone()); }
                let (av_el, ent_pick, picked) = (av.render(client.as_ref(), cx), view_ent.clone(), user.clone());
                list = list.child(div().id(SharedString::from(format!("inv-u-{}", user.id)))
                    .px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).cursor_pointer().flex().items_center().gap(px(SpacingScale::S2))
                    .when(is_sel, |d| d.bg(t.status_info_bg.hsla())).hover(|s| s.bg(t.bg_subtle.hsla()))
                    .on_click(move |_, _, cx| {
                        ent_pick.update(cx, |v, _| if let Some(m) = v.invite_modal.as_mut().filter(|m| m.modal_gen == modal_gen) { m.selected_user = Some(picked.clone()); });
                        cx.refresh_windows();
                    }).child(av_el)
                    .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_strong.hsla()).child(user.name))
                    .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(format!("@{}", user.username))));
            }
        }
        InviteModalKind::Group => {
            if group_results.is_empty() {
                list = list.child(div().p(px(SpacingScale::S3)).text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())
                    .child(if searching { "Searching groups…" } else { "No shareable groups found" }));
            }
            for grp in group_results {
                let is_sel = selected_group.as_ref().is_some_and(|g| g.id == grp.id);
                let (ent_pick, picked) = (view_ent.clone(), grp.clone());
                list = list.child(div().id(SharedString::from(format!("inv-g-{}", grp.id)))
                    .px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).cursor_pointer().flex().items_center().justify_between().gap(px(SpacingScale::S2))
                    .when(is_sel, |d| d.bg(t.status_info_bg.hsla())).hover(|s| s.bg(t.bg_subtle.hsla()))
                    .on_click(move |_, _, cx| {
                        ent_pick.update(cx, |v, _| if let Some(m) = v.invite_modal.as_mut().filter(|m| m.modal_gen == modal_gen) { m.selected_group = Some(picked.clone()); });
                        cx.refresh_windows();
                    })
                    .child(div().flex().flex_col().min_w_0()
                        .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_strong.hsla()).truncate().child(grp.full_path.clone()))
                        .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).truncate().child(grp.name.clone())))
                    .child(GlBadge::new(SharedString::from(format!("inv-gv-{}", grp.id))).label(grp.visibility_label()).variant(GlBadgeVariant::Neutral).render(cx)));
            }
        }
    }
    col.child(list).child(
        div().flex().items_center().gap(px(SpacingScale::S3))
            .child(div().flex_1().flex().flex_col().gap(px(4.0))
                .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_strong.hsla())
                    .child(if kind == InviteModalKind::Member { "Select a role" } else { "Select maximum role" }))
                .child(GlCollapsibleListbox::new("inv-role", role_state).width(GlDropdownWidth::Sm).on_select(|_, _, cx| cx.refresh_windows()).render(window, cx)))
            .child(div().flex_1().flex().flex_col().gap(px(4.0))
                .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_strong.hsla()).child("Access expiration date (optional)"))
                .child(GlDatepicker::new("inv-exp", date_state).width(FormInputWidth::Full).disabled(submitting).render(cx))),
    ).into_any_element()
}
