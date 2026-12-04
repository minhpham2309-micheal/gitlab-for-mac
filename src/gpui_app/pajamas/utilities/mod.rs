//! Pajamas Utilities (7/7 complete: AnimatedNumber, FriendlyWrap, IntersectionObserver,
//! Intersperse, Sprintf, Truncate, TruncateText) plus `GlConfetti`.

pub mod animated_number;
pub mod confetti;
pub mod intersection_observer;
pub mod text_utils;
pub mod truncate;

#[cfg(test)]
mod tests;

pub use self::animated_number::{format_animated_number, GlAnimatedNumber};
pub use self::confetti::{step_confetti_particles, ConfettiParticle, GlConfetti};
pub use self::intersection_observer::{is_bounds_intersecting, GlIntersectionObserver};
pub use self::text_utils::{
    friendly_wrap_text, parse_sprintf_segments, GlFriendlyWrap, GlIntersperse, GlSprintf,
    SprintfSegment,
};
pub use self::truncate::{truncate_text, GlTruncate, GlTruncatePosition, GlTruncateText};
