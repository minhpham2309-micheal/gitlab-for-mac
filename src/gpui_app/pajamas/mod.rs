//! GitLab Pajamas Design System native GPUI facade.
//!
//! Covers brand & product foundations (design tokens, typography, spacing,
//! layout, borders, elevation, iconography, illustrations, file icons, logos,
//! and Tailwind-equivalent style utilities).

pub mod foundations;
pub mod tokens;

pub use self::tokens::{ActivePajamasTokens, PajamasTokens, RawTokenEntry, Rgba8, TokenKind};
