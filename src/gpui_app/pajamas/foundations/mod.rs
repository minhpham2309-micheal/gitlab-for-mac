//! GitLab Pajamas Brand & Product Foundations.
//!
//! Covers design tokens, typography, spacing, responsive layout, borders,
//! elevation, monochrome iconography (511 sprite icons), multi-color file
//! icons (188), multi-color Light/Dark illustrations (253x2), brand logos
//! (124), and Tailwind-equivalent GPUI styling utilities.
//!
//! Design/governance guides on `design.gitlab.com` (Brand introduction,
//! Principles, Glossary, Contribute, Figma resources) are tracked by reference
//! without external marketing links.

pub mod border_elevation;
pub mod error_state;
pub mod file_icon;
pub mod headings;
pub mod icon;
pub mod illustration;
pub mod logo;
pub mod spacing_layout;
pub mod tailwind_ext;
pub mod typography;

#[cfg(test)]
mod tests;

pub use self::border_elevation::{
    concentric_inner_radius, BorderRadius, BorderWidth, FocusRing, ShadowLevel, ZIndex,
};
pub use self::error_state::{
    error_illustration_for_message, error_illustration_for_status, extract_http_status,
    render_error_empty_state, ALL_ERROR_ILLUSTRATIONS,
};
pub use self::file_icon::{all_file_icon_names, resolve_file_icon, GlFileIcon};
pub use self::icon::{all_icon_names, GlIcon, GlIconSize, GlIconVariant};
pub use self::illustration::{all_illustration_names, GlIllustration, GlIllustrationSize};
pub use self::logo::{all_logo_entries, GlLogo, GlLogoVariant};
pub use self::spacing_layout::{Breakpoint, SpacingScale};
pub use self::tailwind_ext::PajamasStyledExt;
pub use self::headings::{apply_heading, HeadingLevel, MarkdownScale};
pub use self::typography::{FontWeightToken, LineHeightToken, TypeScale};
