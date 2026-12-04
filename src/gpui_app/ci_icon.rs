//! Consistent CI status indicators honoring `SpinnerStyle` (`ArcSpinner` vs `GlLoadingIcon`)
//! and `Reduce Motion`.

use gpui_kit::{
    component::Icon,
    px, AnyElement, App, IntoElement as _, Styled as _,
};

use crate::gitlab::pipeline_is_live;
use crate::prefs::SpinnerStyle;

use super::arc_spinner::ArcSpinner;
use super::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use super::pajamas_theme::{status_color, status_icon_path};

/// Backwards-compatible CI status indicator (uses `ArcSpinner` when live, Pajamas SVG when static).
pub fn render_ci_status_icon(status: &str, size_px: f32, dark: bool) -> AnyElement {
    let color = status_color(status, dark);
    if pipeline_is_live(status) {
        ArcSpinner::new().size_px(size_px).color(color).into_any_element()
    } else {
        Icon::empty()
            .path(status_icon_path(status))
            .size(px(size_px))
            .text_color(color)
            .into_any_element()
    }
}

/// Preference-aware CI status indicator honoring `SpinnerStyle::{Arc, Pajamas}` & `Reduce Motion`.
pub fn render_ci_status_icon_styled(
    id: impl Into<gpui_kit::ElementId>,
    status: &str,
    size_px: f32,
    dark: bool,
    style: SpinnerStyle,
    cx: &App,
) -> AnyElement {
    let color = status_color(status, dark);
    if pipeline_is_live(status) {
        match style {
            SpinnerStyle::Arc => ArcSpinner::new().size_px(size_px).color(color).into_any_element(),
            SpinnerStyle::Pajamas => {
                let sz = if size_px >= 24.0 { GlLoadingSize::Md } else { GlLoadingSize::Sm };
                GlLoadingIcon::new(id).size(sz).render(cx)
            }
        }
    } else {
        Icon::empty()
            .path(status_icon_path(status))
            .size(px(size_px))
            .text_color(color)
            .into_any_element()
    }
}
