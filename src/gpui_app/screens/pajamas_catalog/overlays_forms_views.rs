//! Navigation, Overlays, Dropdowns, Search, Forms (16/16), and Table catalog stories (Phases 5–8).

use gpui_kit::{
    component::input::{InputState, TextareaState},
    div, px, AnyElement, App, Entity, IntoElement as _, ParentElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{
    GlBreadcrumb, GlBreadcrumbItem, GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant,
    GlInfiniteScroll, GlKeysetPagination, GlModal, GlNavItem, GlPagination, GlPath, GlPathItem,
    GlPopover, GlTab, GlTabs, GlTree, GlTreeState,
};
use crate::gpui_app::pajamas::dropdowns::{
    GlDisclosureDropdown, GlDisclosureDropdownGroup, GlDisclosureDropdownItem,
};
use crate::gpui_app::pajamas::forms::{
    FormInputWidth, GlFormCharacterCount, GlFormCheckbox, GlFormCheckboxGroup,
    GlFormCheckboxOption, GlFormCombobox, GlFormGroup, GlFormInput, GlFormInputGroup,
    GlFormPasswordInput, GlFormRadioGroup, GlFormRadioOption, GlFormTextarea, GlInputGroupText,
    GlMultiStepFormTemplate, GlMultiStepItem,
};
use crate::gpui_app::pajamas::foundations::SpacingScale;
use crate::gpui_app::pajamas::search::GlSearchBoxByType;
use crate::gpui_app::pajamas::table::{GlTableColumn, GlTableLite, GlTableRow};

/// Navigation, Tree, Overlays & Dropdowns stories (Phases 5–6).
pub fn render_overlays_and_nav_section(
    tree_state: &Entity<GlTreeState>,
    search_in: &Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let crumbs = vec![
        GlBreadcrumbItem::new("c1", "gitlab-org").icon("group"),
        GlBreadcrumbItem::new("c2", "desktop"),
        GlBreadcrumbItem::new("c3", "gitlab-for-mac"),
    ];
    let tabs = vec![GlTab::new("t1", "Overview").badge("12"), GlTab::new("t2", "Pipelines"), GlTab::new("t3", "Settings")];
    let path_items = vec![
        GlPathItem::new("p1", "Plan").metric("2d"),
        GlPathItem::new("p2", "Build").metric("4m"),
        GlPathItem::new("p3", "Release").metric("1m"),
    ];
    let disc_group = GlDisclosureDropdownGroup::new(vec![
        GlDisclosureDropdownItem::action("d1", "Copy branch name", |_, _, _| {}),
        GlDisclosureDropdownItem::action("d2", "Open in catalog", |_, _, _| {}),
    ]);

    let overlay_triggers = div().flex().items_center().gap(px(SpacingScale::S2))
        .child(GlButton::new("cat-open-modal").label("Open GlModal").variant(GlButtonVariant::Confirm).size(GlButtonSize::Small)
            .on_click(|_, w, cx| {
                GlModal::new("Offline Preview Modal")
                    .description("Mounted cleanly on gpui_kit::component::Root dialog layer.")
                    .cancel_label("Close")
                    .open(w, cx);
            }).render(cx))
        .child(GlPopover::new("cat-pop").title("GlPopover").show_close_button(true)
            .trigger(GlButton::new("cat-pop-btn").label("Toggle Popover").category(GlButtonCategory::Secondary).size(GlButtonSize::Small).render(cx))
            .content(|_, _, _| div().child("Focus-scoped Esc closes only this popover."))
            .render(cx))
        .child(GlDisclosureDropdown::new("cat-dd", false, "Actions").group(disc_group).render(window, cx));

    div().flex().flex_col().gap(px(SpacingScale::S4))
        .child(GlBreadcrumb::new("cat-bc", crumbs).render(window, cx))
        .child(GlNavItem::new("cat-nv", "Merge requests").icon("merge-request").active(true).render(window, cx))
        .child(GlTabs::new("cat-tabs", tabs, 0).panel(div().child("Active Pajamas tab panel")).render(window, cx))
        .child(GlPath::new("cat-path", path_items, 1).render(window, cx))
        .child(div().flex().items_center().gap(px(SpacingScale::S4))
            .child(GlPagination::new("cat-pg", 2, 8).render(cx))
            .child(GlKeysetPagination::new("cat-ks", true, true).render(cx)))
        .child(overlay_triggers)
        .child(GlSearchBoxByType::new("cat-sbt", search_in.clone()).render(cx))
        .child(div().h(px(120.0)).child(GlTree::new("cat-tree", tree_state.clone()).render(cx)))
        .into_any_element()
}

/// Form Elements (16/16), Multi-Step Template & Tables stories (Phases 7–8).
pub fn render_forms_and_table_section(
    text_in: &Entity<InputState>,
    pass_in: &Entity<InputState>,
    area_in: &Entity<TextareaState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let cols = vec![GlTableColumn::new("job", "Job"), GlTableColumn::new("stage", "Stage"), GlTableColumn::new("dur", "Duration")];
    let rows = vec![
        GlTableRow::new("r1", vec![("job".into(), "cargo-clippy".into()), ("stage".into(), "verify".into()), ("dur".into(), "00:42".into())]),
        GlTableRow::new("r2", vec![("job".into(), "cargo-test".into()), ("stage".into(), "verify".into()), ("dur".into(), "1m 18s".into())]),
    ];
    let steps = vec![GlMultiStepItem::new("ms1", "Configure").can_advance(true), GlMultiStepItem::new("ms2", "Confirm")];

    div().flex().flex_col().gap(px(SpacingScale::S4))
        .child(GlFormGroup::new("cat-fg", "Repository path").optional(true).help_text("Offline synthetic slug.")
            .control(GlFormInputGroup::new("cat-ig")
                .prepend(GlInputGroupText::new("https://gitlab.example.com/").render(cx))
                .control(GlFormInput::new("cat-fi", text_in.clone()).width(FormInputWidth::Full).render(cx))
                .render(cx))
            .render(cx))
        .child(GlFormPasswordInput::new("cat-pw", pass_in.clone()).render(window, cx))
        .child(GlFormTextarea::new("cat-ta", area_in.clone()).height(60.0).render(cx))
        .child(GlFormCharacterCount::new("Pajamas demo", 80).render(cx))
        .child(GlFormCheckbox::new("cat-cb", "Enable strict lint checks").indeterminate(true).render(cx))
        .child(GlFormCheckboxGroup::new("cat-cbg", vec![GlFormCheckboxOption::new("l", "Light"), GlFormCheckboxOption::new("d", "Dark")], vec!["d".into()]).inline(true).render(cx))
        .child(GlFormRadioGroup::new("cat-rg", vec![GlFormRadioOption::new("Public"), GlFormRadioOption::new("Private")], Some(1)).horizontal().render(cx))
        .child(GlFormCombobox::new("cat-cmb", text_in.clone(), vec!["main".into(), "develop".into(), "release".into()]).render(window, cx))
        .child(GlMultiStepFormTemplate::new("cat-ms", steps, 0).body(div().child("Step 1 synthetic form body")).render(window, cx))
        .child(GlTableLite::new("cat-tbl", cols, rows).render(cx))
        .child(GlInfiniteScroll::new("cat-inf", 20).total_items(100).has_more(true).render(cx))
        .into_any_element()
}
