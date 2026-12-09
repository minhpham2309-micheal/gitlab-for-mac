//! Pajamas Table components (`GlTableLite` and full virtualized `GlTable`).

#[allow(clippy::module_inception)]
pub mod table;
pub mod table_header;
pub mod table_lite;

#[cfg(test)]
mod tests;

pub use self::table::{GlTable, GlTableSelectionMode, GlTableSort, GlTableState};
pub use self::table_lite::{
    GlTableAlign, GlTableColors, GlTableColumn, GlTableDensity, GlTableLite, GlTableRow,
};
