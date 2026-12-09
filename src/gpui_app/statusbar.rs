use gpui_kit::{
    component::{status_bar::StatusBar, ActiveTheme as _},
    div, App, IntoElement, ParentElement as _, Styled as _,
};

use super::pajamas::{
    components::{GlBadge, GlBadgeVariant},
    loading::{render_app_spinner, GlLoadingSize},
    tokens::ActivePajamasTokens as _,
};
use super::state::AppState;

pub fn render_status_bar(state: &AppState, cx: &App) -> impl IntoElement + use<> {
    let mono = cx.theme().mono_font_family.clone();
    let t = cx.pajamas();
    let host = state
        .active_host
        .as_ref()
        .map(|h| h.hostname.clone())
        .unwrap_or_else(|| "no host".into());
    let user = state
        .current_user
        .as_ref()
        .map(|u| format!("@{}", u.username))
        .or_else(|| {
            state
                .active_host
                .as_ref()
                .and_then(|h| h.user.as_ref().map(|u| format!("@{u}")))
        })
        .unwrap_or_else(|| "signed out".into());
    let live_dot = state.active_tab().summary.following_log.then(|| {
        GlBadge::new("statusbar-live-log")
            .icon("status_running")
            .label("Live log")
            .variant(GlBadgeVariant::Info)
            .render(cx)
    });
    let spinner_style = state.prefs.spinner_style();

    let mut bar = StatusBar::new()
        .bg(gpui_kit::transparent_black())
        .border_t_0()
        .left(
            div()
                .flex()
                .items_center()
                .gap_2()
                .children(state.is_busy().then(|| {
                    render_app_spinner("statusbar-busy-spin", GlLoadingSize::Sm, spinner_style, cx)
                }))
                .child(state.status.clone()),
        );

    if let Some(pill) = live_dot {
        bar = bar.right(pill);
    }

    bar.right(div().text_color(t.text_default.hsla()).child(user))
        .right(div().text_color(t.text_subtle.hsla()).child("·"))
        .right(
            div()
                .font_family(mono)
                .text_color(t.text_subtle.hsla())
                .child(host),
        )
}
