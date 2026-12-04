//! Pajamas utility components (`GlAnimatedNumber`, `GlConfetti`, plus Phase 8 utilities).

pub mod animated_number;
pub mod confetti;

pub use self::animated_number::{format_animated_number, GlAnimatedNumber};
pub use self::confetti::{step_confetti_particles, ConfettiParticle, GlConfetti};
