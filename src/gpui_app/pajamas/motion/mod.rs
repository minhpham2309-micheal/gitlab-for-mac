//! GitLab Pajamas Motion Engine built on `gpui_kit::base::motion`.
//!
//! Provides exact Pajamas duration tokens (`100/200/400/500/600/650ms`),
//! easing curves (including unclamped expressive overshoot and piecewise linear
//! chevron bounce), and a per-subtree [`MotionContext`] so Catalog previews can
//! simulate `Reduce Motion` without ever mutating global `App` state.

pub mod presets;
pub mod stroke_path;

#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    base::motion::{Easing, Transition},
    App,
};

/// Official Pajamas animation durations from `variables.scss` and Brand Motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DurationToken {
    /// `100ms` — list item hover/focus, tab border-radius.
    Fast,
    /// `200ms` — buttons, badges, toggles, tab indicator, toast reflow, dropdowns, icon morphs.
    Medium,
    /// `400ms` — animated icon keyframe animations.
    Slow,
    /// `500ms` — active click feedback.
    Feedback,
    /// `600ms` — progress bar transform, studio bloom cross-fade, position transitions.
    Complex,
    /// `650ms` — brand icon expressive reveal timing.
    BrandReveal,
}

impl DurationToken {
    pub const fn millis(self) -> u64 {
        match self {
            Self::Fast => 100,
            Self::Medium => 200,
            Self::Slow => 400,
            Self::Feedback => 500,
            Self::Complex => 600,
            Self::BrandReveal => 650,
        }
    }

    pub const fn duration(self) -> Duration {
        Duration::from_millis(self.millis())
    }
}

/// Evaluate a CSS `cubic-bezier(x1, y1, x2, y2)` at `t in [0, 1]` without clamping `y`.
///
/// Supports expressive overshoot curves where `y1` or `y2` lies outside `[0, 1]`.
pub fn unclamped_cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }

    let sample_x = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * x1 + 3.0 * inv * u * u * x2 + u * u * u
    };
    let sample_dx = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * x1 + 6.0 * inv * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2)
    };
    let sample_y = |u: f32| {
        let inv = 1.0 - u;
        3.0 * inv * inv * u * y1 + 3.0 * inv * u * u * y2 + u * u * u
    };

    let mut u = t;
    for _ in 0..8 {
        let err = sample_x(u) - t;
        if err.abs() < 1e-6 { return sample_y(u); }
        let dx = sample_dx(u);
        if dx.abs() < 1e-6 { break; }
        u = (u - err / dx).clamp(0.0, 1.0);
    }
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    u = t;
    for _ in 0..24 {
        let x = sample_x(u);
        if (x - t).abs() < 1e-6 { break; }
        if x < t { lo = u; } else { hi = u; }
        u = 0.5 * (lo + hi);
    }
    sample_y(u)
}

/// Evaluate CSS `linear(...)` piecewise stops sorted by progress `(t, value)`.
pub fn piecewise_linear(stops: &[(f32, f32)], t: f32) -> f32 {
    if stops.is_empty() {
        return t.clamp(0.0, 1.0);
    }
    let t = t.clamp(0.0, 1.0);
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for pair in stops.windows(2) {
        let (t0, v0) = pair[0];
        let (t1, v1) = pair[1];
        if t <= t1 {
            let span = (t1 - t0).max(1e-6);
            let frac = ((t - t0) / span).clamp(0.0, 1.0);
            return v0 + (v1 - v0) * frac;
        }
    }
    stops[stops.len() - 1].1
}

/// Official Pajamas easing curves matching `variables.scss` and `animated_icon.scss`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PajamasEasing {
    Linear,
    DefaultEase,
    #[default]
    OutCubic,
    EaseInOut,
    ExpressiveOvershoot,
    ChevronBounce,
}

const CHEVRON_BOUNCE_STOPS: &[(f32, f32)] = &[(0.0, 1.0), (0.16, 1.29), (1.0, 1.0)];

impl PajamasEasing {
    pub fn sample(self, t: f32) -> f32 {
        match self {
            Self::Linear => t.clamp(0.0, 1.0),
            Self::DefaultEase => unclamped_cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
            Self::OutCubic => unclamped_cubic_bezier(0.22, 0.61, 0.36, 1.0, t),
            Self::EaseInOut => unclamped_cubic_bezier(0.42, 0.0, 0.58, 1.0, t),
            Self::ExpressiveOvershoot => unclamped_cubic_bezier(0.34, 1.56, 0.64, 1.0, t),
            Self::ChevronBounce => piecewise_linear(CHEVRON_BOUNCE_STOPS, t),
        }
    }

    pub fn to_gpui_easing(self) -> Easing {
        match self {
            Self::Linear => Easing::Linear,
            Self::DefaultEase => Easing::cubic_bezier(0.25, 0.1, 0.25, 1.0).expect("valid"),
            Self::OutCubic => Easing::cubic_bezier(0.22, 0.61, 0.36, 1.0).expect("valid"),
            Self::EaseInOut => Easing::cubic_bezier(0.42, 0.0, 0.58, 1.0).expect("valid"),
            Self::ExpressiveOvershoot | Self::ChevronBounce => {
                Easing::Custom(Rc::new(move |t| self.sample(t)))
            }
        }
    }
}

/// Per-subtree reduced-motion policy.
///
/// When `reduce_motion_override` is `Some(flag)`, components within that subtree
/// honor `flag` without mutating global `App::reduce_motion()`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct MotionContext {
    pub reduce_motion_override: Option<bool>,
}

impl MotionContext {
    pub const fn system() -> Self { Self { reduce_motion_override: None } }
    pub const fn with_override(reduce: Option<bool>) -> Self { Self { reduce_motion_override: reduce } }
    pub const fn reduced() -> Self { Self { reduce_motion_override: Some(true) } }
    pub const fn allowed() -> Self { Self { reduce_motion_override: Some(false) } }
    pub fn is_reduced(self, cx: &App) -> bool {
        self.reduce_motion_override.unwrap_or_else(|| cx.reduce_motion())
    }
    pub fn effective_duration(self, token: DurationToken, cx: &App) -> Duration {
        if self.is_reduced(cx) { Duration::ZERO } else { token.duration() }
    }
}

/// Build a `gpui_kit::base::motion::Transition` bound to Pajamas tokens and [`MotionContext`].
pub fn pajamas_transition(
    duration: DurationToken,
    easing: PajamasEasing,
    motion_ctx: MotionContext,
    cx: &App,
) -> Transition {
    Transition::new(motion_ctx.effective_duration(duration, cx)).easing(easing.to_gpui_easing())
}
