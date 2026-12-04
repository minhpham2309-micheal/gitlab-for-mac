//! Pajamas loading & feedback animations (`GlLoadingIcon`, `GlSkeletonLoader`,
//! `GlDashboardSkeleton`, `GlProgressBar`) with `ArcSpinner` style bridging.

pub mod loading_icon;
pub mod progress_bar;
pub mod skeleton_loader;

#[cfg(test)]
mod tests;

pub use self::loading_icon::{GlLoadingIcon, GlLoadingSize, GlLoadingVariant};
pub use self::progress_bar::{GlProgressBar, GlProgressSize, GlProgressVariant};
pub use self::skeleton_loader::{GlDashboardSkeleton, GlSkeletonLoader};
