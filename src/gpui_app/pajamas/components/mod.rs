//! Pajamas interactive & display component primitives (Phases 3–5, 8).

pub mod accordion;
pub mod alert;
pub mod attribute_list;
pub mod avatar;
pub mod badge;
pub mod banner;
pub mod breadcrumb;
pub mod breadcrumb_overflow;
pub mod broadcast_message;
pub mod button;
pub mod button_colors;
pub mod button_extras;
pub mod card;
pub mod collapse;
pub mod color_mode_toggle;
pub mod drawer;
pub mod empty_state;
pub mod experiment_badge;
pub mod infinite_scroll;
pub mod label;
pub mod link;
pub mod markdown;
pub mod modal;
pub mod nav_item;
pub mod pagination;
pub mod path;
pub mod popover;
pub mod segmented_control;
pub mod tabs;
pub mod tabs_scrollable;
pub mod toast;
pub mod toggle;
pub mod token;
pub mod token_selector;
pub mod tooltip;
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
pub use self::badge::{GlBadge, GlBadgeVariant};
pub use self::banner::{GlBanner, GlBannerVariant};
pub use self::breadcrumb::{GlBreadcrumb, GlBreadcrumbItem, GlBreadcrumbSize};
pub use self::breadcrumb_overflow::{partition_breadcrumb, BreadcrumbPartition};
pub use self::broadcast_message::{GlBroadcastMessage, GlBroadcastTheme, GlBroadcastType};
pub use self::button::{
    GlButton, GlButtonCategory, GlButtonGroupEdge, GlButtonSize, GlButtonVariant,
};
pub use self::button_extras::{
    GlButtonGroup, GlClearIconButton, GlClipboardButton, GlCloseButton, GlSortDirection, GlSorting,
};
pub use self::card::GlCard;
pub use self::collapse::GlCollapse;
pub use self::color_mode_toggle::{GlAppearanceDropdown, GlColorModeToggle};
pub use self::drawer::{GlDrawer, GlDrawerController, GlDrawerVariant};
pub use self::empty_state::{GlEmptyState, GlEmptyStateMode};
pub use self::experiment_badge::{GlExperimentBadge, GlExperimentStage};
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
pub use self::popover::{GlPopover, GlPopoverTrigger};
pub use self::segmented_control::{GlSegmentedControl, GlSegmentedOption};
pub use self::tabs::{next_tab_index, GlTab, GlTabs};
pub use self::tabs_scrollable::GlScrollableTabs;
pub use self::toast::{push_gl_toast, GlToast, GlToastVariant, GL_TOAST_MAX_WIDTH_PX};
pub use self::toggle::{GlToggle, GlToggleLabelPosition};
pub use self::token::{GlToken, GlTokenVariant};
pub use self::token_selector::{GlTokenSelector, GlTokenSelectorState};
pub use self::tooltip::{GlTooltip, GlTooltipPlacement};
pub use self::tree::GlTree;
pub use self::tree_model::{
    GlTreeExpandAction, GlTreeFlatRow, GlTreeKeyOutcome, GlTreeNode, GlTreeState,
};

pub(super) fn child_id(
    parent: &gpui_kit::ElementId,
    suffix: impl Into<gpui_kit::SharedString>,
) -> gpui_kit::ElementId {
    gpui_kit::ElementId::NamedChild(parent.clone().into(), suffix.into())
}

pub(super) fn keyed_focus_handle(
    parent: &gpui_kit::ElementId,
    suffix: impl Into<gpui_kit::SharedString>,
    existing: Option<gpui_kit::FocusHandle>,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) -> gpui_kit::FocusHandle {
    existing.unwrap_or_else(|| {
        let id = child_id(parent, suffix);
        window.use_keyed_state(id, cx, |_, cx| cx.focus_handle()).read(cx).clone()
    })
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ActionColors {
    pub bg: gpui_kit::Hsla,
    pub hover_bg: gpui_kit::Hsla,
    pub active_bg: gpui_kit::Hsla,
    pub fg: gpui_kit::Hsla,
    pub border: gpui_kit::Hsla,
}

impl ActionColors {
    pub(super) fn resolve(selected: bool, dark: bool) -> Self {
        use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k};
        let tk = |key: &str| require_token_color(key, dark);
        if selected {
            Self {
                bg: tk(k::ACTION_SELECTED_BACKGROUND_COLOR_DEFAULT),
                hover_bg: tk(k::ACTION_SELECTED_BACKGROUND_COLOR_HOVER),
                active_bg: tk(k::ACTION_SELECTED_BACKGROUND_COLOR_ACTIVE),
                fg: tk(k::ACTION_SELECTED_FOREGROUND_COLOR_DEFAULT),
                border: tk(k::ACTION_SELECTED_BORDER_COLOR_DEFAULT),
            }
        } else {
            Self {
                bg: tk(k::ACTION_NEUTRAL_BACKGROUND_COLOR_DEFAULT),
                hover_bg: tk(k::ACTION_NEUTRAL_BACKGROUND_COLOR_HOVER),
                active_bg: tk(k::ACTION_NEUTRAL_BACKGROUND_COLOR_ACTIVE),
                fg: tk(k::ACTION_NEUTRAL_FOREGROUND_COLOR_DEFAULT),
                border: tk(k::ACTION_NEUTRAL_BORDER_COLOR_DEFAULT),
            }
        }
    }
}
