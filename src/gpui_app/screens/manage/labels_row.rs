use gpui_kit::{
    base::Align, div, px, AnyElement, Context, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, TestSupportExt as _, Window,
};

use crate::gitlab::{ProjectLabel, ProjectPermissions};
use crate::nav::Screen;

use super::super::super::pajamas::{
    components::{
        GlButton, GlButtonCategory, GlButtonSize, GlLabel, GlLink, GlLinkVariant,
    },
    dropdowns::{
        GlDisclosureDropdown, GlDisclosureDropdownGroup, GlDisclosureDropdownItem, GlDropdownWidth,
    },
    foundations::{BorderRadius, FontWeightToken, SpacingScale, TypeScale},
    tokens::ActivePajamasTokens as _,
};
use super::labels::LabelsView;

pub fn render_labels_sections(
    view: &LabelsView,
    prioritized: &[ProjectLabel],
    other: &[ProjectLabel],
    perms: ProjectPermissions,
    window: &mut Window,
    cx: &mut Context<LabelsView>,
) -> AnyElement {
    let mut col = div().flex().flex_col().gap(px(SpacingScale::S5)).w_full();
    if !prioritized.is_empty() {
        col = col.child(render_section("Prioritized labels", "prio", prioritized, view, perms, window, cx));
    }
    if !other.is_empty() {
        let heading = if prioritized.is_empty() { "Labels" } else { "Other labels" };
        col = col.child(render_section(heading, "other", other, view, perms, window, cx));
    }
    col.into_any_element()
}

fn render_section(
    heading: &str,
    prefix: &str,
    items: &[ProjectLabel],
    view: &LabelsView,
    perms: ProjectPermissions,
    window: &mut Window,
    cx: &mut Context<LabelsView>,
) -> AnyElement {
    let t = cx.pajamas();
    let mut box_el = div()
        .id(SharedString::from(format!("lbl-sec-{prefix}")))
        .w_full().flex().flex_col().overflow_hidden().rounded(BorderRadius::Lg.px())
        .border_1().border_color(t.border_default.hsla()).bg(t.bg_default.hsla())
        .child(
            div().w_full().px(px(SpacingScale::S4)).py(px(SpacingScale::S2))
                .bg(t.bg_subtle.hsla()).border_b_1().border_color(t.border_subtle.hsla())
                .text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Semibold.weight())
                .text_color(t.text_heading.hsla()).child(heading.to_string()),
        );

    for lbl in items {
        box_el = box_el.child(render_label_row(lbl, view, perms, window, cx));
    }
    box_el.test_support().into_any_element()
}

fn render_label_row(
    label: &ProjectLabel,
    view: &LabelsView,
    perms: ProjectPermissions,
    window: &mut Window,
    cx: &mut Context<LabelsView>,
) -> AnyElement {
    let t = cx.pajamas();
    let lid = label.id;
    let total_issues = label.open_issues_count + label.closed_issues_count;
    let mrs_count = label.open_merge_requests_count;
    let (st_iss, st_mr) = (view.state.clone(), view.state.clone());

    let mut left = div().flex_1().min_w_0().flex().flex_col().gap(px(4.0))
        .child(
            div().flex().items_center().flex_wrap().gap(px(SpacingScale::S2))
                .child(GlLabel::new(SharedString::from(format!("lbl-pill-{lid}")), label.name.clone(), label.color.clone()).render(cx))
                .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla())
                    .child(if label.is_project_label { "Project label" } else { "Group label" })),
        );

    if let Some(desc) = label.description.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        left = left.child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(desc.to_string()));
    }

    left = left.child(
        div().flex().items_center().gap(px(SpacingScale::S3)).text_size(TypeScale::S100.px())
            .child(GlLink::new(SharedString::from(format!("lbl-iss-{lid}")), format!("{total_issues} issues"))
                .variant(GlLinkVariant::Meta)
                .on_activate(move |_, _, cx| st_iss.update(cx, |s, cx| s.set_screen(Screen::Issues, cx))).render(cx))
            .child(GlLink::new(SharedString::from(format!("lbl-mr-{lid}")), format!("{mrs_count} merge requests"))
                .variant(GlLinkVariant::Meta)
                .on_activate(move |_, _, cx| st_mr.update(cx, |s, cx| s.set_screen(Screen::MergeRequests, cx))).render(cx)),
    );

    let mut right = div().flex().items_center().gap(px(SpacingScale::S2)).flex_shrink_0();
    if !perms.is_read_only() {
        let (ent_sub, l_sub) = (cx.entity().clone(), label.clone());
        right = right.child(
            GlButton::new(SharedString::from(format!("lbl-sub-{lid}")))
                .label(if label.subscribed { "Unsubscribe" } else { "Subscribe" })
                .category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                .on_click(move |_, w, cx| ent_sub.update(cx, |v, cx| v.toggle_subscribe(l_sub.clone(), w, cx)))
                .render(cx),
        );
    }
    if perms.can_manage_labels() && label.is_project_label && !label.archived {
        let (ent_star, l_star) = (cx.entity().clone(), label.clone());
        right = right.child(
            GlButton::new(SharedString::from(format!("lbl-star-{lid}")))
                .icon(if label.priority.is_some() { "star" } else { "star-o" })
                .category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                .on_click(move |_, w, cx| ent_star.update(cx, |v, cx| v.toggle_priority(l_star.clone(), w, cx)))
                .render(cx),
        );
    }
    if perms.can_manage_labels() && label.is_project_label {
        let open = view.open_row_menu == Some(lid);
        let (ent_ed, ent_pro, ent_arch, ent_del, ent_open) = (
            cx.entity().clone(), cx.entity().clone(), cx.entity().clone(), cx.entity().clone(), cx.entity().clone(),
        );
        let (l_ed, l_pro, l_arch, l_del) = (label.clone(), label.clone(), label.clone(), label.clone());
        let mut items = vec![
            GlDisclosureDropdownItem::action("edit", "Edit", move |_, w, cx| {
                ent_ed.update(cx, |v, cx| v.open_edit_label_form(&l_ed, w, cx));
            }).icon("pencil"),
        ];
        if perms.can_promote_labels() && !label.archived {
            items.push(
                GlDisclosureDropdownItem::action("promote", "Promote to group label", move |_, w, cx| {
                    ent_pro.update(cx, |v, cx| v.confirm_promote_label(l_pro.clone(), w, cx));
                }).icon("group"),
            );
        }
        if label.archived {
            items.push(
                GlDisclosureDropdownItem::action("unarchive", "Unarchive", move |_, w, cx| {
                    ent_arch.update(cx, |v, cx| v.unarchive_label(l_arch.clone(), w, cx));
                }).icon("archive"),
            );
        } else {
            items.push(
                GlDisclosureDropdownItem::action("archive", "Archive", move |_, w, cx| {
                    ent_arch.update(cx, |v, cx| v.confirm_archive_label(l_arch.clone(), w, cx));
                }).icon("archive"),
            );
        }
        items.push(
            GlDisclosureDropdownItem::action("delete", "Delete", move |_, w, cx| {
                ent_del.update(cx, |v, cx| v.confirm_delete_label(l_del.clone(), w, cx));
            }).icon("remove").danger(true),
        );
        right = right.child(
            GlDisclosureDropdown::new(SharedString::from(format!("lbl-menu-{lid}")), open, "")
                .icon_only("ellipsis_v").width(GlDropdownWidth::Sm).align(Align::End)
                .group(GlDisclosureDropdownGroup::new(items))
                .on_open_change(move |o, _, cx| ent_open.update(cx, |v, cx| {
                    v.open_row_menu = o.then_some(lid);
                    cx.notify();
                }))
                .render(window, cx),
        );
    }

    div().id(SharedString::from(format!("lbl-row-{lid}"))).w_full().px(px(SpacingScale::S4)).py(px(SpacingScale::S3))
        .border_b_1().border_color(t.border_subtle.hsla()).flex().items_center().justify_between().gap(px(SpacingScale::S4))
        .hover(move |s| s.bg(t.bg_subtle.hsla()))
        .child(left).child(right)
        .test_support().into_any_element()
}
