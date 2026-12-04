//! Pajamas interactive & display component primitives (Phases 3–5, 8).

pub mod accordion;
pub mod alert;
pub mod attribute_list;
pub mod avatar;
pub mod badge;
pub mod banner;
pub mod broadcast_message;
pub mod button;
pub mod button_extras;
pub mod card;
pub mod collapse;
pub mod empty_state;
pub mod label;
pub mod link;
pub mod markdown;
pub mod segmented_control;
pub mod toast;
pub mod token;
pub mod toggle;

#[cfg(test)]
mod tests;

pub use self::accordion::{GlAccordion, GlAccordionItem, GlAccordionMode, GlAccordionState};
pub use self::alert::{GlAlert, GlAlertLayout, GlAlertVariant};
pub use self::attribute_list::{GlAttributeItem, GlAttributeLayout, GlAttributeList};
pub use self::avatar::{
    GlAvatar, GlAvatarLabeled, GlAvatarLink, GlAvatarShape, GlAvatarSize, GlAvatarsInline,
};
pub use self::badge::{GlBadge, GlBadgeVariant, GlExperimentBadge, GlExperimentStage};
pub use self::banner::{GlBanner, GlBannerVariant};
pub use self::broadcast_message::{GlBroadcastMessage, GlBroadcastTheme, GlBroadcastType};
pub use self::button::{GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant};
pub use self::button_extras::{
    GlButtonGroup, GlClearIconButton, GlClipboardButton, GlCloseButton, GlSortDirection, GlSorting,
};
pub use self::card::GlCard;
pub use self::collapse::GlCollapse;
pub use self::empty_state::{GlEmptyState, GlEmptyStateMode};
pub use self::label::{contrast_foreground_for_hex, parse_label_hex, GlLabel};
pub use self::link::{GlLink, GlLinkVariant};
pub use self::markdown::{
    extract_all_image_sources, sanitize_gitlab_html, sanitize_markdown_source, GlMarkdown,
};
pub use self::segmented_control::{GlSegmentedControl, GlSegmentedOption};
pub use self::toast::{push_gl_toast, GlToast, GlToastVariant, GL_TOAST_MAX_WIDTH_PX};
pub use self::toggle::{GlColorModeToggle, GlToggle, GlToggleLabelPosition};
pub use self::token::{GlToken, GlTokenSelector, GlTokenSelectorState, GlTokenVariant};
