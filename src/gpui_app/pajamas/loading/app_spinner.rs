//! Shared preference-aware app spinner dispatching `SpinnerStyle::{Pajamas, Arc}`.

use gpui_kit::{AnyElement, App, ElementId, Hsla, IntoElement as _};

use crate::gpui_app::arc_spinner::ArcSpinner;
use crate::prefs::SpinnerStyle;

use super::loading_icon::{GlLoadingIcon, GlLoadingSize};

/// Render a busy indicator honoring the user's configured [`SpinnerStyle`].
pub fn render_app_spinner(
    id: impl Into<ElementId>,
    size: GlLoadingSize,
    style: SpinnerStyle,
    cx: &App,
) -> AnyElement {
    GlLoadingIcon::new(id).size(size).render_for_style(style, cx)
}

/// Render a semantically tinted busy indicator honoring [`SpinnerStyle`].
pub fn render_app_spinner_colored(
    id: impl Into<ElementId>,
    size: GlLoadingSize,
    style: SpinnerStyle,
    color: Hsla,
    cx: &App,
) -> AnyElement {
    GlLoadingIcon::new(id).size(size).color(color).render_for_style(style, cx)
}

/// Render a tinted CI/status spinner preserving exact pixel diameter under `SpinnerStyle::Arc`.
pub fn render_app_spinner_px(
    id: impl Into<ElementId>,
    size_px: f32,
    style: SpinnerStyle,
    color: Hsla,
    cx: &App,
) -> AnyElement {
    match style {
        SpinnerStyle::Arc => ArcSpinner::new().id(id).size_px(size_px).color(color).into_element(),
        SpinnerStyle::Pajamas => {
            let sz = if size_px >= 24.0 { GlLoadingSize::Md } else { GlLoadingSize::Sm };
            GlLoadingIcon::new(id).size(sz).color(color).render(cx)
        }
    }
}
