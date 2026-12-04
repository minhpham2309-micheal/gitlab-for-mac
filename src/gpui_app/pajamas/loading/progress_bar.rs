//! Pajamas `GlProgressBar` with `600ms OutCubic` fill transform and semantic variants.

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    div, px, relative, AnyElement, App, ElementId, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::BorderRadius;
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _, PajamasTokens};

/// Semantic progress bar variants matching `@gitlab/ui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlProgressVariant {
    #[default]
    Primary,
    Success,
    Warning,
    Danger,
}

impl GlProgressVariant {
    pub fn color(self, dark: bool) -> Hsla {
        let t = PajamasTokens::for_mode(dark);
        match self {
            Self::Primary => token_color("progress-bar.indicator.color.info", dark)
                .unwrap_or_else(|| t.status_info_icon.hsla()),
            Self::Success => token_color("progress-bar.indicator.color.success", dark)
                .unwrap_or_else(|| t.status_success_icon.hsla()),
            Self::Warning => token_color("progress-bar.indicator.color.warning", dark)
                .unwrap_or_else(|| t.status_warning_icon.hsla()),
            Self::Danger => token_color("progress-bar.indicator.color.danger", dark)
                .unwrap_or_else(|| t.status_danger_icon.hsla()),
        }
    }
}

/// Height preset for [`GlProgressBar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlProgressSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl GlProgressSize {
    pub const fn height_px(self) -> f32 {
        match self {
            Self::Sm => 4.0,
            Self::Md => 8.0,
            Self::Lg => 12.0,
        }
    }
}

/// Pajamas progress bar animating fill ratio over `600ms OutCubic`.
#[derive(Debug, Clone)]
pub struct GlProgressBar {
    id: ElementId,
    value: f32,
    max: f32,
    variant: GlProgressVariant,
    size: GlProgressSize,
    motion_ctx: MotionContext,
}

impl GlProgressBar {
    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            id: id.into(),
            value,
            max: 100.0,
            variant: GlProgressVariant::Primary,
            size: GlProgressSize::Md,
            motion_ctx: MotionContext::system(),
        }
    }

    pub fn max(mut self, max: f32) -> Self { self.max = max.max(1e-6); self }
    pub fn variant(mut self, variant: GlProgressVariant) -> Self { self.variant = variant; self }
    pub fn size(mut self, size: GlProgressSize) -> Self { self.size = size; self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }

    pub fn target_fraction(&self) -> f32 {
        (self.value / self.max).clamp(0.0, 1.0)
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let track = token_color("progress-bar.track.color", dark).unwrap_or_else(|| t.bg_strong.hsla());
        let fill = self.variant.color(dark);
        let target = self.target_fraction();
        let frac = if self.motion_ctx.is_reduced(cx) {
            target
        } else {
            let policy = Transition::new(DurationToken::Complex.duration())
                .easing(PajamasEasing::OutCubic.to_gpui_easing())
                .reduced_motion(ReducedMotion::Finish);
            transition(self.id.clone(), target, policy, window, cx)
        };
        let h = px(self.size.height_px());

        div()
            .id(self.id)
            .w_full()
            .h(h)
            .rounded(BorderRadius::Full.px())
            .bg(track)
            .overflow_hidden()
            .child(
                div()
                    .h_full()
                    .w(relative(frac.clamp(0.0, 1.0)))
                    .rounded(BorderRadius::Full.px())
                    .bg(fill),
            )
            .into_any_element()
    }
}
