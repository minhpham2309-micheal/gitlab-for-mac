pub mod activity;
mod activity_events;
pub mod activity_model;
mod activity_row;
pub mod labels;
mod labels_actions;
mod labels_confirms;
mod labels_events;
mod labels_form;
pub mod labels_model;
mod labels_row;
pub mod members;
mod members_actions;
mod members_cells;
mod members_editor;
mod members_events;
mod members_invite_body;
pub mod members_invite_modal;
pub mod members_model;
mod members_subtables;
mod members_table;

pub use activity::ActivityView;
pub use labels::LabelsView;
pub use members::MembersView;

pub(super) fn open_gitlab_url_with_feedback(
    url: &str,
    origin: &url::Origin,
    token: &str,
    state: &gpui_kit::Entity<super::super::state::AppState>,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) {
    match super::super::safe_url::safe_open_gitlab_url(url, origin, Some(token)) {
        Ok(msg) => state.update(cx, |s, cx| s.set_status(msg, cx)),
        Err(err) => super::super::pajamas::components::push_gl_toast(
            super::super::pajamas::components::GlToast::danger(err),
            window,
            cx,
        ),
    }
}
