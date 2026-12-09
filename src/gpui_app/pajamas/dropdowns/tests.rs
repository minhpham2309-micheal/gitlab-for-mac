//! Unit tests for Pajamas dropdown tokens, width presets, and `GlListboxState`.

use super::{GlDropdownColors, GlDropdownWidth, GlListboxGroup, GlListboxItem, GlListboxState};

#[test]
fn listbox_single_and_multi_selection_filtering_and_keyboard_navigation() {
    let items = vec![
        GlListboxItem::new("open", "Open").secondary_text("Active issues"),
        GlListboxItem::new("locked", "Locked").disabled(true),
        GlListboxItem::new("closed", "Closed"),
    ];

    let mut single = GlListboxState::single(items.clone());
    assert_eq!(single.trigger_summary("Pick state").as_ref(), "Pick state");
    assert_eq!(single.highlighted_index, 0);
    // ArrowDown skips the disabled middle item ("locked", index 1) and lands on "closed" (index 2).
    assert_eq!(single.handle_key("down"), None);
    assert_eq!(single.highlighted_index, 2);
    // ArrowUp skips back over index 1 to index 0.
    assert_eq!(single.handle_key("up"), None);
    assert_eq!(single.highlighted_index, 0);
    // End jumps to last enabled item (2); Home jumps to first enabled item (0).
    assert_eq!(single.handle_key("end"), None);
    assert_eq!(single.highlighted_index, 2);
    assert_eq!(single.handle_key("home"), None);
    assert_eq!(single.highlighted_index, 0);
    // Space / Enter confirm enabled item.
    assert_eq!(single.handle_key("space").as_deref(), Some("open"));
    assert_eq!(single.trigger_summary("Pick state").as_ref(), "Open");
    // Disabled option cannot be selected even if highlighted_index is forced onto it.
    single.highlighted_index = 1;
    assert_eq!(single.handle_key("enter"), None);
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
    assert_ne!(light.selected_bg, dark.selected_bg);
    assert_eq!(GlDropdownWidth::Md.min_width_px(), 248.0);
    assert_eq!(GlDropdownWidth::Fluid.min_width_px(), 248.0);
    assert_eq!(GlDropdownWidth::Fluid.max_width_px(), 456.0);
    assert!(GlDropdownWidth::Sm.min_width_px() < GlDropdownWidth::Lg.min_width_px());
}
