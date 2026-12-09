//! Pajamas `GlProgressBar`: `Default` neutral + semantic variants, `16px` default height +
//! arbitrary height prop, square inner fill edge, `aria_label`, and `600ms OutCubic` transition.

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    div, px, relative, AnyElement, App, ElementId, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::BorderRadius;
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _};

/// Pajamas Web default `GlProgressBar` height (`1rem = 16px`).
pub const PROGRESS_DEFAULT_HEIGHT_PX: f32 = 16.0;

/// Semantic progress bar variants matching `@gitlab/ui` (`Default` neutral + `Info`/`Primary`/`Success`/`Warning`/`Danger`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlProgressVariant {
    #[default]
    Default,
    Info,
    Primary,
    Success,
    Warning,
    Danger,
}

impl GlProgressVariant {
    pub fn color(self, dark: bool) -> Hsla {
        match self {
            Self::Default => require_token_color(k::PROGRESS_BAR_INDICATOR_COLOR_DEFAULT, dark),
            Self::Info | Self::Primary => require_token_color(k::PROGRESS_BAR_INDICATOR_COLOR_INFO, dark),
            Self::Success => require_token_color(k::PROGRESS_BAR_INDICATOR_COLOR_SUCCESS, dark),
            Self::Warning => require_token_color(k::PROGRESS_BAR_INDICATOR_COLOR_WARNING, dark),
            Self::Danger => require_token_color(k::PROGRESS_BAR_INDICATOR_COLOR_DANGER, dark),
        }
    }
}

/// Optional compact height presets for [`GlProgressBar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlProgressSize { Sm, #[default] Md, Lg }

impl GlProgressSize {
    pub const fn height_px(self) -> f32 {
        match self { Self::Sm => 4.0, Self::Md => 8.0, Self::Lg => 12.0 }
    }
}

/// Pajamas progress bar animating fill ratio over `600ms OutCubic`.
#[derive(Debug, Clone)]
pub struct GlProgressBar {
    id: ElementId,
    value: f32,
    max: f32,
    variant: GlProgressVariant,
    height_px: f32,
    aria_label: SharedString,
    motion_ctx: MotionContext,
}

impl GlProgressBar {
    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            id: id.into(),
            value,
            max: 100.0,
            variant: GlProgressVariant::Default,
            height_px: PROGRESS_DEFAULT_HEIGHT_PX,
            aria_label: "Progress bar".into(),
            motion_ctx: MotionContext::system(),
        }
    }

    pub fn max(mut self, max: f32) -> Self { self.max = max.max(1e-6); self }
    pub fn variant(mut self, variant: GlProgressVariant) -> Self { self.variant = variant; self }
    pub fn size(mut self, size: GlProgressSize) -> Self { self.height_px = size.height_px(); self }
    pub fn height(mut self, h_px: f32) -> Self { self.height_px = h_px.max(2.0); self }
    pub fn height_px(&self) -> f32 { self.height_px }
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self { self.aria_label = label.into(); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r); self
    }

    pub fn target_fraction(&self) -> f32 {
        (self.value / self.max).clamp(0.0, 1.0)
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let track = require_token_color(k::PROGRESS_BAR_TRACK_COLOR, dark);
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

        // Rounded outer track clips left edge while inner fill keeps square right edge per Pajamas spec.
        div()
            .id(self.id)
            .role(Role::ProgressIndicator)
            .aria_label(self.aria_label)
            .w_full()
            .h(px(self.height_px))
            .rounded(BorderRadius::Full.px())
            .bg(track)
            .overflow_hidden()
            .child(div().h_full().w(relative(frac.clamp(0.0, 1.0))).bg(fill))
            .into_any_element()
    }
}
