use gpui_kit::{
    component::{tooltip::Tooltip, ActiveTheme as _, Icon, IconName},
    div, prelude::FluentBuilder as _, px, App, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::nav::Screen;

use super::safe_url::safe_open_url;
use super::state::AppState;

/// Exact GitLab Studio `.ai-navigation-rail` width (`40px`) that reveals `bloom-side`.
pub const STUDIO_RIGHT_RAIL_WIDTH: f32 = 40.0;

fn rail_icon_btn(
    id: &'static str,
    icon: Icon,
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
        .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
        .on_click(move |_, w, cx| on_click(w, cx))
        .child(icon.size_4())
        .test_support()
}

/// Transparent 40px right utility rail matching GitLab Studio's `.ai-navigation-rail`.
pub fn render_studio_right_rail<F: Fn(&mut Window, &mut App) + 'static>(
    state: &Entity<AppState>,
    panel_open: bool,
    on_toggle_panel: F,
    cx: &App,
) -> impl IntoElement + use<F> {
    let st = state.read(cx);
    let tab = st.active_tab();
    let on_console = tab.screen == Screen::Console;
    let active_web = tab.summary.active_web_url.clone();

    let toggle_icon = Icon::new(if panel_open {
        IconName::PanelRightClose
    } else {
        IconName::PanelRightOpen
    });
    let toggle_btn = rail_icon_btn(
        "studio-right-rail-toggle",
        toggle_icon,
        "Workspace panel (⌘⇧\\)",
        panel_open,
        cx,
        on_toggle_panel,
    );

    let console_st = state.clone();
    let console_btn = rail_icon_btn(
        "studio-right-rail-console",
        Icon::empty().path("icons/glab-terminal.svg"),
        "glab Console",
        on_console,
        cx,
        move |_, cx| console_st.update(cx, |s, cx| s.set_screen(Screen::Console, cx)),
    );

    let web_btn = active_web.map(|url| {
        let web_st = state.clone();
        rail_icon_btn(
            "studio-right-rail-web",
            Icon::new(IconName::ExternalLink),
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
