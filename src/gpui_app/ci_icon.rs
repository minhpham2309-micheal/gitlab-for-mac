use gpui_kit::{
    component::{spinner::Spinner, Icon, Sizable as _},
    px, AnyElement, IntoElement as _, Styled as _,
};

use crate::gitlab::pipeline_is_live;

use super::pajamas_theme::{status_color, status_icon_path};

/// Renders a consistent CI status indicator: animated `Spinner` while a pipeline/stage is live
/// (`running`, `pending`, `preparing`, `canceling`, `created`, etc.), and the Pajamas status SVG
/// icon for terminal/static states.
pub fn render_ci_status_icon(status: &str, size_px: f32, dark: bool) -> AnyElement {
    let color = status_color(status, dark);
    if pipeline_is_live(status) {
        if size_px >= 20.0 {
            Spinner::new().small().color(color).into_any_element()
        } else {
            Spinner::new().xsmall().color(color).into_any_element()
        }
    } else {
        Icon::empty()
            .path(status_icon_path(status))
            .size(px(size_px))
            .text_color(color)
            .into_any_element()
    }
}
