//! Pajamas `GlCollapse` built directly on `gpui_kit::base::Collapsible` + `MotionReveal`
//! driven by Pajamas `200ms OutCubic` transition (zero double-reveal spring conflict).

use gpui_kit::{
    base::{
        motion::{transition, ReducedMotion, Transition},
        Collapsible as BaseCollapsible,
    },
    AnyElement, App, ElementId, IntoElement, Window,
};

use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};

/// Animated vertical collapsible container built on `gpui_kit::base::Collapsible`.
pub struct GlCollapse {
    id: ElementId,
    visible: bool,
    motion_ctx: MotionContext,
    child: AnyElement,
}

impl GlCollapse {
    pub fn new(id: impl Into<ElementId>, visible: bool, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            visible,
            motion_ctx: MotionContext::system(),
            child: child.into_any_element(),
        }
    }

    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let target = if self.visible { 1.0_f32 } else { 0.0_f32 };
        let progress = if self.motion_ctx.is_reduced(cx) {
            target
        } else {
            let policy = Transition::new(DurationToken::Medium.duration())
                .easing(PajamasEasing::OutCubic.to_gpui_easing())
                .reduced_motion(ReducedMotion::Finish);
            transition(self.id.clone(), target, policy, window, cx)
        };
        BaseCollapsible::new()
            .open(self.visible || progress > 0.001)
            .reveal(self.id, progress)
            .content(self.child)
            .into_any_element()
    }
}
