//! Unit tests for `GlTableState` sorting, single/multi selection, and `GlTableColors`.

use super::{GlTableColors, GlTableColumn, GlTableRow, GlTableSelectionMode, GlTableState};

#[test]
fn table_state_sorting_and_single_multi_selection_work() {
    let cols = vec![
        GlTableColumn::new("name", "Name").sortable(true),
        GlTableColumn::new("status", "Status"),
    ];
    let rows = vec![
        GlTableRow::new("2", vec![("name".into(), "Zulu".into()), ("status".into(), "ok".into())]),
        GlTableRow::new("1", vec![("name".into(), "Alpha".into()), ("status".into(), "ok".into())]),
    ];

    let mut st = GlTableState::new(cols, rows).selection_mode(GlTableSelectionMode::Multi);
    st.toggle_sort("name");
    assert_eq!(st.sorted_indices(), vec![1, 0]);
    st.toggle_sort("name");
    assert_eq!(st.sorted_indices(), vec![0, 1]);
    // Non-sortable column is ignored.
    st.toggle_sort("status");
    assert_eq!(st.sort.as_ref().unwrap().column_key.as_ref(), "name");

    st.toggle_select("1");
    st.toggle_select("2");
    assert_eq!(st.selected_ids.len(), 2);
    st.clear_selection();
    assert!(st.selected_ids.is_empty());

    st.selection_mode = GlTableSelectionMode::Single;
    st.toggle_select("1");
    st.toggle_select("2");
    assert_eq!(st.selected_ids, vec!["2"]);

    assert_ne!(GlTableColors::resolve(false).header_bg, GlTableColors::resolve(true).header_bg);
}
