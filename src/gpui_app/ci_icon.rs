use gpui_kit::{
    component::Icon,
    px, AnyElement, IntoElement as _, Styled as _,
};

use crate::gitlab::pipeline_is_live;

use super::arc_spinner::ArcSpinner;
use super::pajamas_theme::{status_color, status_icon_path};

/// Renders a consistent CI status indicator: animated 3-ring `ArcSpinner` while a pipeline/stage
/// is live (`running`, `pending`, `preparing`, `canceling`, `created`, etc.), and the Pajamas
/// status SVG icon for terminal/static states.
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
