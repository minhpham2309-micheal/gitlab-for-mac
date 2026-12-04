//! Pajamas interactive & display component primitives (Phases 3–5, 8).

pub mod accordion;
pub mod alert;
pub mod attribute_list;
pub mod avatar;
pub mod badge;
pub mod banner;
pub mod breadcrumb;
pub mod broadcast_message;
pub mod button;
pub mod button_extras;
pub mod card;
pub mod collapse;
pub mod drawer;
pub mod empty_state;
pub mod infinite_scroll;
pub mod label;
pub mod link;
pub mod markdown;
pub mod modal;
pub mod nav_item;
pub mod pagination;
pub mod path;
pub mod segmented_control;
pub mod tabs;
pub mod toast;
pub mod token;
pub mod toggle;
pub mod tooltip_popover;
pub mod tree;
pub mod tree_model;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_nav_overlays;

pub use self::accordion::{GlAccordion, GlAccordionItem, GlAccordionMode, GlAccordionState};
pub use self::alert::{GlAlert, GlAlertLayout, GlAlertVariant};
pub use self::attribute_list::{GlAttributeItem, GlAttributeLayout, GlAttributeList};
pub use self::avatar::{
    GlAvatar, GlAvatarLabeled, GlAvatarLink, GlAvatarShape, GlAvatarSize, GlAvatarsInline,
};
pub use self::badge::{GlBadge, GlBadgeVariant, GlExperimentBadge, GlExperimentStage};
pub use self::banner::{GlBanner, GlBannerVariant};
pub use self::breadcrumb::{partition_breadcrumb, BreadcrumbPartition, GlBreadcrumb, GlBreadcrumbItem};
pub use self::broadcast_message::{GlBroadcastMessage, GlBroadcastTheme, GlBroadcastType};
pub use self::button::{GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant};
pub use self::button_extras::{
    GlButtonGroup, GlClearIconButton, GlClipboardButton, GlCloseButton, GlSortDirection, GlSorting,
};
pub use self::card::GlCard;
pub use self::collapse::GlCollapse;
pub use self::drawer::{GlDrawer, GlDrawerController, GlDrawerVariant};
pub use self::empty_state::{GlEmptyState, GlEmptyStateMode};
pub use self::infinite_scroll::{GlInfiniteScroll, INFINITE_SCROLL_DEPRECATION_NOTE};
pub use self::label::{contrast_foreground_for_hex, parse_label_hex, GlLabel};
pub use self::link::{GlLink, GlLinkVariant};
pub use self::markdown::{
    extract_all_image_sources, sanitize_gitlab_html, sanitize_markdown_source, GlMarkdown,
};
pub use self::modal::{GlModal, GlModalAction, GlModalSize, GlModalVariant};
pub use self::nav_item::{GlNavItem, NavItemColors};
pub use self::pagination::{compute_page_window, GlKeysetPagination, GlPageItem, GlPagination};
pub use self::path::{GlPath, GlPathItem};
pub use self::segmented_control::{GlSegmentedControl, GlSegmentedOption};
pub use self::tabs::{next_tab_index, GlScrollableTabs, GlTab, GlTabs};
pub use self::toast::{push_gl_toast, GlToast, GlToastVariant, GL_TOAST_MAX_WIDTH_PX};
pub use self::toggle::{GlColorModeToggle, GlToggle, GlToggleLabelPosition};
pub use self::token::{GlToken, GlTokenSelector, GlTokenSelectorState, GlTokenVariant};
pub use self::tooltip_popover::{GlPopover, GlPopoverTrigger, GlTooltip, GlTooltipPlacement};
pub use self::tree::GlTree;
pub use self::tree_model::{
    GlTreeExpandAction, GlTreeFlatRow, GlTreeKeyOutcome, GlTreeNode, GlTreeState,
};
