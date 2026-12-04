//! High-level Pajamas motion presets built on `gpui_kit::base::motion`.
//!
//! Includes presence fade/drawer slide presets, `MotionReveal` collapse helper,
//! toast reflow transition, and state color transition — all honoring both
//! global `App::reduce_motion()` and per-subtree [`MotionContext`].

use gpui_kit::{
    base::{
        animation::EffectTransition,
        motion::{
            transition, MotionReveal, MotionStatus, Presence, PresencePhase, PresenceSample,
            ReducedMotion, Transition, TransitionId,
        },
    },
    px, AnyElement, App, ElementId, IntoElement, Styled, Window,
};

use super::{pajamas_transition, DurationToken, MotionContext, PajamasEasing};

fn instant_presence(present: bool) -> PresenceSample {
    PresenceSample {
        phase: if present { PresencePhase::Present } else { PresencePhase::Absent },
        progress: if present { 1.0 } else { 0.0 },
        status: MotionStatus::Finished,
    }
}

/// Pajamas `200ms OutCubic` opacity fade enter/exit presence sample.
pub fn fade_presence(
    id: impl Into<TransitionId>,
    present: bool,
    motion_ctx: MotionContext,
    window: &mut Window,
    cx: &mut App,
) -> PresenceSample {
    if motion_ctx.is_reduced(cx) {
        return instant_presence(present);
    }
    let policy = Transition::new(DurationToken::Medium.duration())
        .easing(PajamasEasing::OutCubic.to_gpui_easing());
    Presence::new(id, present).transition(policy).sample(window, cx)
}

/// Pajamas `200ms OutCubic` right-edge drawer slide enter/exit presence sample.
pub fn drawer_slide_presence(
    id: impl Into<TransitionId>,
    present: bool,
    motion_ctx: MotionContext,
    window: &mut Window,
    cx: &mut App,
) -> PresenceSample {
    if motion_ctx.is_reduced(cx) {
        return instant_presence(present);
    }
    let policy = Transition::new(DurationToken::Medium.duration())
        .easing(PajamasEasing::OutCubic.to_gpui_easing());
    Presence::new(id, present).transition(policy).sample(window, cx)
}

/// Compute horizontal translate offset in pixels for a right-anchored drawer (`0` = open).
pub fn drawer_slide_offset_px(width_px: f32, progress: f32) -> f32 {
    width_px.max(0.0) * (1.0 - progress.clamp(0.0, 1.0))
}

/// Measured vertical collapse/expand reveal using `gpui_kit::base::MotionReveal`.
///
/// Built directly on `MotionReveal` + Pajamas `200ms OutCubic` (no double-reveal
/// conflict with `gpui_kit::component::collapsible::Collapsible`).
pub fn collapse_motion_reveal(
    id: impl Into<ElementId>,
    expanded: bool,
    motion_ctx: MotionContext,
    child: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = id.into();
    let target = if expanded { 1.0_f32 } else { 0.0_f32 };
    let progress = if motion_ctx.is_reduced(cx) {
        target
    } else {
        let policy = Transition::new(DurationToken::Medium.duration())
            .easing(PajamasEasing::OutCubic.to_gpui_easing())
            .reduced_motion(ReducedMotion::Finish);
        transition(id.clone(), target, policy, window, cx)
    };
    MotionReveal::new(id, progress, child).into_any_element()
}

/// Pajamas `200ms OutCubic` toast stack reflow transition.
pub fn toast_reflow_transition(motion_ctx: MotionContext, cx: &App) -> Transition {
    pajamas_transition(DurationToken::Medium, PajamasEasing::OutCubic, motion_ctx, cx)
}

/// Pajamas `100ms OutCubic` hover/focus/active state color transition.
pub fn state_color_transition(motion_ctx: MotionContext, cx: &App) -> Transition {
    pajamas_transition(DurationToken::Fast, PajamasEasing::OutCubic, motion_ctx, cx)
}

/// Apply a Pajamas opacity fade-in (`0.04 -> 1.0`) honoring `App::reduce_motion()`.
pub fn enter_fade<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    element: E,
    duration: DurationToken,
    cx: &App,
) -> AnyElement {
    if cx.reduce_motion() {
        return element.into_any_element();
    }
    EffectTransition::new(duration.duration())
        .ease(|t| PajamasEasing::OutCubic.sample(t))
        .fade(0.04, 1.0)
        .apply(element, id)
        .into_any_element()
}

/// Apply a Pajamas vertical glide + fade enter transition (`offset_px -> 0`) honoring `App::reduce_motion()`.
pub fn enter_fade_slide_y<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    element: E,
    offset_px: f32,
    duration: DurationToken,
    cx: &App,
) -> AnyElement {
    if cx.reduce_motion() {
        return element.into_any_element();
    }
    EffectTransition::new(duration.duration())
        .ease(|t| PajamasEasing::OutCubic.sample(t))
        .fade(0.04, 1.0)
        .slide_y(px(offset_px), px(0.0))
        .apply(element, id)
        .into_any_element()
}

/// Apply a Pajamas horizontal glide + fade enter transition (`offset_px -> 0`) honoring `App::reduce_motion()`.
pub fn enter_fade_slide_x<E: IntoElement + Styled + 'static>(
    id: impl Into<ElementId>,
    element: E,
    offset_px: f32,
    duration: DurationToken,
    cx: &App,
) -> AnyElement {
    if cx.reduce_motion() {
        return element.into_any_element();
    }
    EffectTransition::new(duration.duration())
        .ease(|t| PajamasEasing::OutCubic.sample(t))
        .fade(0.04, 1.0)
        .slide_x(px(offset_px), px(0.0))
        .apply(element, id)
        .into_any_element()
}
