//! Unit tests for `GlTableState` null-last sorting, indeterminate multi-select, density, and `GlTableColors`.

use super::{
    GlTableColors, GlTableColumn, GlTableDensity, GlTableRow, GlTableSelectionMode, GlTableState,
};

#[test]
fn table_state_null_last_sorting_indeterminate_selection_and_tokens_work() {
    let cols = vec![
        GlTableColumn::new("name", "Name").sortable(true),
        GlTableColumn::new("status", "Status"),
    ];
    let rows = vec![
        GlTableRow::new("3", vec![("name".into(), "".into()), ("status".into(), "empty".into())]),
        GlTableRow::new("2", vec![("name".into(), "Zulu".into()), ("status".into(), "ok".into())]),
        GlTableRow::new("1", vec![("name".into(), "Alpha".into()), ("status".into(), "ok".into())]),
    ];

    let mut st = GlTableState::new(cols, rows).selection_mode(GlTableSelectionMode::Multi);
    // Ascending: Alpha, Zulu, empty (null always last).
    st.toggle_sort("name");
    assert_eq!(st.sorted_indices(), vec![2, 1, 0]);
    // Descending: Zulu, Alpha, empty (null STILL last).
    st.toggle_sort("name");
    assert_eq!(st.sorted_indices(), vec![1, 2, 0]);
    // Non-sortable column is ignored.
    st.toggle_sort("status");
    assert_eq!(st.sort.as_ref().unwrap().column_key.as_ref(), "name");

    assert!(!st.is_selection_indeterminate());
    st.toggle_select("1");
    assert!(st.is_selection_indeterminate());
    st.select_all();
    assert_eq!(st.selected_ids.len(), 3);
    assert!(!st.is_selection_indeterminate());
    st.clear_selection();
    assert!(st.selected_ids.is_empty());

    st.selection_mode = GlTableSelectionMode::Single;
    st.toggle_select("1");
    st.toggle_select("2");
    assert_eq!(st.selected_ids, vec!["2"]);

    assert_eq!(GlTableDensity::Default.cell_padding_px(), 16.0);
    assert_eq!(GlTableDensity::Small.cell_padding_px(), 8.0);

    let light = GlTableColors::resolve(false);
    let dark = GlTableColors::resolve(true);
    assert_eq!(light.header_bg.a, 0.0);
    assert_eq!(dark.header_bg.a, 0.0);
    assert_ne!(light.row_hover_bg, dark.row_hover_bg);
    assert_ne!(light.row_selected_bg, dark.row_selected_bg);
    assert_ne!(light.sorting_icon, dark.sorting_icon);
    assert_ne!(light.border, dark.border);
}
