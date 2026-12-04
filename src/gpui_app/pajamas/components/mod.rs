//! Pajamas interactive & display component primitives (Phases 3–5, 8).

pub mod avatar;
pub mod badge;
pub mod button;
pub mod button_extras;
pub mod label;
pub mod link;
pub mod segmented_control;
pub mod token;
pub mod toggle;

#[cfg(test)]
mod tests;

pub use self::avatar::{
    GlAvatar, GlAvatarLabeled, GlAvatarLink, GlAvatarShape, GlAvatarSize, GlAvatarsInline,
};
pub use self::badge::{GlBadge, GlBadgeVariant, GlExperimentBadge, GlExperimentStage};
pub use self::button::{GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant};
pub use self::button_extras::{
    GlButtonGroup, GlClearIconButton, GlClipboardButton, GlCloseButton, GlSortDirection, GlSorting,
};
pub use self::label::{contrast_foreground_for_hex, parse_label_hex, GlLabel};
pub use self::link::{GlLink, GlLinkVariant};
pub use self::segmented_control::{GlSegmentedControl, GlSegmentedOption};
pub use self::toggle::{GlColorModeToggle, GlToggle, GlToggleLabelPosition};
pub use self::token::{GlToken, GlTokenSelector, GlTokenSelectorState, GlTokenVariant};
