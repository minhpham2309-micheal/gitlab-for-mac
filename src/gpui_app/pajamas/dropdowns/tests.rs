//! Unit tests for Pajamas dropdown tokens, width presets, and `GlListboxState`.

use super::{GlDropdownColors, GlDropdownWidth, GlListboxGroup, GlListboxItem, GlListboxState};

#[test]
fn listbox_single_and_multi_selection_filtering_and_keyboard_navigation() {
    let items = vec![
        GlListboxItem::new("open", "Open").secondary_text("Active issues"),
        GlListboxItem::new("closed", "Closed"),
        GlListboxItem::new("locked", "Locked").disabled(true),
    ];

    let mut single = GlListboxState::single(items.clone());
    assert_eq!(single.trigger_summary("Pick state").as_ref(), "Pick state");
    assert!(single.toggle_value("open"));
    assert_eq!(single.trigger_summary("Pick state").as_ref(), "Open");
    // Disabled option cannot be selected.
    assert!(!single.toggle_value("locked"));
    assert!(!single.is_selected("locked"));

    let mut multi = GlListboxState::from_groups(vec![GlListboxGroup::named("Status", items)], true);
    multi.select_all();
    assert_eq!(multi.selected.len(), 2); // excludes disabled
    assert_eq!(multi.trigger_summary("Pick").as_ref(), "2 selected");

    multi.set_search_query("active");
    let filtered = multi.filtered_flat();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].value.as_ref(), "open");

    // Keyboard down wraps and Enter toggles.
    assert_eq!(multi.handle_key("down"), None);
    assert_eq!(multi.handle_key("enter").as_deref(), Some("open"));
    assert!(!multi.is_selected("open"));

    multi.clear_all();
    assert!(multi.selected.is_empty());
}

#[test]
fn dropdown_tokens_and_widths_resolve() {
    let light = GlDropdownColors::resolve(false);
    let dark = GlDropdownColors::resolve(true);
    assert_ne!(light.bg, dark.bg);
    assert!(GlDropdownWidth::Sm.min_width_px() < GlDropdownWidth::Lg.min_width_px());
}
