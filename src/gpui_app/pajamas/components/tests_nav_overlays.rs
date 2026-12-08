//! Unit tests for Phase 5 navigation, tree model, pagination, tabs, modal, and drawer helpers.

use super::{
    compute_page_window, next_tab_index, partition_breadcrumb, GlBreadcrumbSize, GlDrawerVariant,
    GlModal, GlModalSize, GlPageItem, GlTab, GlTreeExpandAction, GlTreeKeyOutcome, GlTreeNode,
    GlTreeState, NavItemColors,
};

#[test]
fn breadcrumb_partition_collapses_leading_items_for_pajamas_overflow() {
    let p_small = partition_breadcrumb(3, 4);
    assert_eq!(p_small.leading, vec![0, 1, 2]);
    assert!(p_small.collapsed.is_empty());
    assert!(p_small.trailing.is_empty());

    let p_big = partition_breadcrumb(6, 3);
    assert!(p_big.leading.is_empty());
    assert_eq!(p_big.collapsed, vec![0, 1, 2, 3]);
    assert_eq!(p_big.trailing, vec![4, 5]);
}

#[test]
fn tabs_roving_keyboard_navigation_skips_disabled_tabs() {
    let tabs = vec![
        GlTab::new("a", "Overview"),
        GlTab::new("b", "Disabled").disabled(true),
        GlTab::new("c", "Pipelines"),
    ];
    assert_eq!(next_tab_index(&tabs, 0, "right"), Some(2));
    assert_eq!(next_tab_index(&tabs, 2, "left"), Some(0));
    assert_eq!(next_tab_index(&tabs, 2, "home"), Some(0));
    assert_eq!(next_tab_index(&tabs, 0, "end"), Some(2));
}

#[test]
fn pagination_window_emits_smart_ellipses() {
    let full = compute_page_window(3, 5, 1);
    assert_eq!(full.len(), 5);
    let mid = compute_page_window(10, 20, 1);
    assert_eq!(
        mid,
        vec![
            GlPageItem::Page(1),
            GlPageItem::Ellipsis,
            GlPageItem::Page(9),
            GlPageItem::Page(10),
            GlPageItem::Page(11),
            GlPageItem::Ellipsis,
            GlPageItem::Page(20),
        ]
    );
}

#[test]
fn tree_lazy_branch_emits_needs_load_and_preserves_selection_after_set_children() {
    let mut state = GlTreeState::new(vec![
        GlTreeNode::branch("src", "src"),
        GlTreeNode::leaf("readme", "README.md").file_path("README.md"),
    ]);
    state.select("src");

    // Expanding an unloaded branch (is_branch == true && children.is_empty()) requests lazy load.
    let act = state.handle_key("right");
    assert_eq!(act, Some(GlTreeKeyOutcome::Expand(GlTreeExpandAction::NeedsLoad("src".into()))));
    assert!(state.flatten_visible()[0].loading);

    // Async arrival populates children while preserving selected_id == "src".
    assert!(state.set_children(
        "src",
        vec![GlTreeNode::leaf("src/lib.rs", "lib.rs").file_path("src/lib.rs")],
    ));
    assert_eq!(state.selected_id().map(|s| s.as_ref()), Some("src"));
    let rows = state.flatten_visible();
    assert_eq!(rows.len(), 3);
    assert!(!rows[0].loading);
    assert_eq!(rows[1].id.as_ref(), "src/lib.rs");
    assert_eq!(rows[1].depth, 1);

    // Arrow down selects child; Left arrow jumps back to parent.
    assert_eq!(state.handle_key("down"), Some(GlTreeKeyOutcome::Selected("src/lib.rs".into())));
    assert_eq!(state.handle_key("left"), Some(GlTreeKeyOutcome::Selected("src".into())));
}

#[test]
fn modal_sizes_dismissible_guard_drawer_widths_and_nav_colors_resolve() {
    assert_eq!(GlModalSize::Sm.resolve_width_px(1200.0), 512.0);
    assert_eq!(GlModalSize::Md.resolve_width_px(1200.0), 768.0);
    assert_eq!(GlModalSize::Lg.resolve_width_px(1200.0), 990.0);
    assert!((GlModalSize::Xl.resolve_width_px(1200.0) - 1176.0).abs() < 0.01);
    assert_eq!(GlModalSize::Xl.resolve_width_px(800.0), 990.0);
    assert!(!GlModal::new("Installing").dismissible(false).is_dismissible());

    assert_eq!(GlBreadcrumbSize::Sm.height_px(), 24.0);
    assert_eq!(GlBreadcrumbSize::Md.height_px(), 32.0);

    assert_eq!(GlDrawerVariant::Default.width_px(), 400.0);
    assert_eq!(GlDrawerVariant::Sidebar.width_px(), 290.0);

    let light = NavItemColors::resolve(false);
    let dark = NavItemColors::resolve(true);
    assert_ne!(light.active_bg, dark.active_bg);
    assert_ne!(light.hover_bg, light.press_bg);
}
