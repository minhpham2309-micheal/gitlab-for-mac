//! GitLab Pajamas Design System native GPUI facade.
//!
//! Covers brand & product foundations (design tokens, typography, spacing,
//! layout, borders, elevation, iconography, illustrations, file icons, logos,
//! Tailwind-equivalent style utilities), the Pajamas Motion Engine, all 13
//! vector animated icons, loading animations, and utilities.

pub mod a11y;
pub mod animated_icons;
pub mod charts;
pub mod components;
pub mod content;
pub mod dashboards;
pub mod directives;
pub mod dropdowns;
pub mod forms;
pub mod foundations;
pub mod loading;
pub mod motion;
pub mod objects;
pub mod patterns;
pub mod search;
pub mod table;
pub mod tokens;
pub mod utilities;

pub use self::tokens::{ActivePajamasTokens, PajamasTokens, RawTokenEntry, Rgba8, TokenKind};
