//! Transparent 40px GitLab Studio utility rail with Pajamas `GlButton`, `GlAnimatedSidebarIcon` & `GlTooltip`.

use std::rc::Rc;

use gpui_kit::{
    div, px, App, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Role, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Toggled, Window,
};

use crate::nav::Screen;

use super::pajamas::{
    animated_icons::{AnimatedIconProps, GlAnimatedSidebarIcon},
    components::{
        button::resolve_button_colors, GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant,
        GlTooltip,
    },
    foundations::{BorderRadius, FocusRing, GlIconSize},
    tokens::ActivePajamasTokens as _,
};
use super::safe_url::safe_open_url;
use super::state::AppState;

/// Exact GitLab Studio `.ai-navigation-rail` width (`40px`) that reveals `bloom-side`.
pub const STUDIO_RIGHT_RAIL_WIDTH: f32 = 40.0;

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
    let dark = cx.pajamas_is_dark();
    let btn_colors = resolve_button_colors(
        GlButtonCategory::Tertiary,
        GlButtonVariant::Default,
        panel_open,
        dark,
    );
    let toggle_fh = window
        .use_keyed_state("studio-right-rail-toggle-fh", cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let toggle_icon = GlAnimatedSidebarIcon::new(
        AnimatedIconProps::new("studio-right-rail-sb-ico", panel_open)
            .size(GlIconSize::Px16)
            .color(btn_colors.fg),
    )
    .render(window, cx);

    let on_toggle = Rc::new(on_toggle_panel);
    let on_toggle_key = on_toggle.clone();
    let toggle_btn = div()
        .id("studio-right-rail-toggle")
        .role(Role::Button)
        .aria_label("Workspace panel")
        .aria_toggled(if panel_open { Toggled::True } else { Toggled::False })
        .track_focus(&toggle_fh)
        .focus(move |s| s.shadow(FocusRing::shadows(dark)))
        .w(px(GlButtonSize::Small.height_px()))
        .h(px(GlButtonSize::Small.height_px()))
        .rounded(BorderRadius::Lg.px())
        .border_1()
        .border_color(btn_colors.border)
        .bg(btn_colors.bg)
        .text_color(btn_colors.fg)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| {
            s.bg(btn_colors.bg_hover)
                .border_color(btn_colors.border_hover)
                .text_color(btn_colors.fg_hover)
        })
        .active(move |s| {
            s.bg(btn_colors.bg_active)
                .border_color(btn_colors.border_active)
                .text_color(btn_colors.fg_active)
        })
        .tooltip(|w, cx| GlTooltip::new("Workspace panel (⌘⇧\\)").build(w, cx))
        .on_click(move |_, w, cx| on_toggle(w, cx))
        .on_key_down(move |ev: &KeyDownEvent, w, cx| {
            if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                cx.stop_propagation();
                on_toggle_key(w, cx);
            }
        })
        .child(toggle_icon)
        .test_support();

    let console_st = state.clone();
    let console_btn = GlButton::new("studio-right-rail-console")
        .category(GlButtonCategory::Tertiary)
        .size(GlButtonSize::Small)
        .icon("terminal")
        .selected(on_console)
        .tooltip("glab Console")
        .aria_label("glab Console")
        .on_click(move |_, _, cx| console_st.update(cx, |s, cx| s.set_screen(Screen::Console, cx)))
        .render_focusable(window, cx);

    let web_btn = active_web.map(|url| {
        let web_st = state.clone();
        GlButton::new("studio-right-rail-web")
            .category(GlButtonCategory::Tertiary)
            .size(GlButtonSize::Small)
            .icon("external-link")
            .tooltip("Open current page in browser")
            .aria_label("Open current page in browser")
            .on_click(move |_, _, cx| {
                let msg = match safe_open_url(&url) { Ok(m) | Err(m) => m };
                web_st.update(cx, |s, cx| s.set_status(msg, cx));
            })
            .render_focusable(window, cx)
    });

    div()
        .id("studio-right-rail")
        .w(px(STUDIO_RIGHT_RAIL_WIDTH))
        .h_full()
        .flex_shrink_0()
        .pt_1()
        .flex()
        .flex_col()
        .items_center()
        .gap_1p5()
        .child(toggle_btn)
        .child(console_btn)
        .children(web_btn)
        .test_support()
}
