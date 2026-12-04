//! Transparent 40px GitLab Studio utility rail with Pajamas `GlAnimatedSidebarIcon` & `GlTooltip`.

use gpui_kit::{
    component::ActiveTheme as _,
    div, prelude::FluentBuilder as _, px, AnyElement, App, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::nav::Screen;

use super::pajamas::{
    animated_icons::{AnimatedIconProps, GlAnimatedSidebarIcon},
    components::GlTooltip,
    foundations::{GlIcon, GlIconSize},
    tokens::ActivePajamasTokens as _,
};
use super::safe_url::safe_open_url;
use super::state::AppState;

/// Exact GitLab Studio `.ai-navigation-rail` width (`40px`) that reveals `bloom-side`.
pub const STUDIO_RIGHT_RAIL_WIDTH: f32 = 40.0;

fn rail_icon_btn(
    id: &'static str,
    icon: AnyElement,
    tip: &'static str,
    active: bool,
    cx: &App,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let active_bg = theme.secondary_hover.opacity(0.75);
    let hover_bg = theme.secondary_hover.opacity(0.6);
    div()
        .id(id)
        .w(px(28.)).h(px(28.)).rounded_md()
        .flex().items_center().justify_center().cursor_pointer()
        .text_color(if active { theme.foreground } else { theme.muted_foreground })
        .when(active, |d| d.bg(active_bg))
        .hover(move |s| s.bg(hover_bg).text_color(theme.foreground))
        .tooltip(move |w, cx| GlTooltip::new(tip).build(w, cx))
        .on_click(move |_, w, cx| on_click(w, cx))
        .child(icon)
        .test_support()
}

/// Transparent 40px right utility rail matching GitLab Studio's `.ai-navigation-rail`.
pub fn render_studio_right_rail<F: Fn(&mut Window, &mut App) + 'static>(
    state: &Entity<AppState>,
    panel_open: bool,
    on_toggle_panel: F,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<F> {
    let (on_console, active_web) = {
        let st = state.read(cx);
        let tab = st.active_tab();
        (tab.screen == Screen::Console, tab.summary.active_web_url.clone())
    };
    let t = cx.pajamas();
    let toggle_color = if panel_open { t.icon_strong.hsla() } else { t.icon_subtle.hsla() };
    let toggle_icon = GlAnimatedSidebarIcon::new(
        AnimatedIconProps::new("studio-right-rail-sb-ico", panel_open)
            .size(GlIconSize::Px16)
            .color(toggle_color),
    )
    .render(window, cx)
    .into_any_element();

    let toggle_btn = rail_icon_btn(
        "studio-right-rail-toggle",
        toggle_icon,
        "Workspace panel (⌘⇧\\)",
        panel_open,
        cx,
        on_toggle_panel,
    );

    let console_color = if on_console { t.icon_strong.hsla() } else { t.icon_subtle.hsla() };
    let console_icon = GlIcon::new("terminal").size(GlIconSize::Px16).color(console_color).build(cx).into_any_element();
    let console_st = state.clone();
    let console_btn = rail_icon_btn(
        "studio-right-rail-console",
        console_icon,
        "glab Console",
        on_console,
        cx,
        move |_, cx| console_st.update(cx, |s, cx| s.set_screen(Screen::Console, cx)),
    );

    let web_btn = active_web.map(|url| {
        let web_st = state.clone();
        let web_icon = GlIcon::new("external-link").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx).into_any_element();
        rail_icon_btn(
            "studio-right-rail-web",
            web_icon,
            "Open current page in browser",
            false,
            cx,
            move |_, cx| {
                let msg = match safe_open_url(&url) { Ok(m) | Err(m) => m };
                web_st.update(cx, |s, cx| s.set_status(msg, cx));
            },
        )
    });

    div()
        .id("studio-right-rail")
        .w(px(STUDIO_RIGHT_RAIL_WIDTH))
        .h_full()
        .flex_shrink_0()
        .pt_1()
        .flex().flex_col().items_center().gap_1p5()
        .child(toggle_btn)
        .child(console_btn)
        .children(web_btn)
        .test_support()
}
