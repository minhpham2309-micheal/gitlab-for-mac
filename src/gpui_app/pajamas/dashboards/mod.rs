//! Pajamas Dashboard layout & panel components (`GlDashboardPanel`, `GlDashboardLayout`).

pub mod dashboard_layout;
pub mod dashboard_panel;

#[cfg(test)]
mod tests;

pub use self::dashboard_layout::{GlDashboardLayout, GlDashboardTile};
pub use self::dashboard_panel::{GlDashboardPanel, GlDashboardPanelState};
