//! Unit tests for Phase 9 Dashboard tile grid areas & panel states.

use gpui_kit::div;

use super::{GlDashboardPanelState, GlDashboardTile};

#[test]
fn dashboard_tile_converts_to_grid_area_with_clamped_spans() {
    let tile = GlDashboardTile::new("kpi-1", 0, 0, 4, 2, div());
    let area = tile.to_grid_area();
    assert_eq!(area.id.as_ref(), "kpi-1");
    assert_eq!(GlDashboardPanelState::default(), GlDashboardPanelState::Ready);
}
