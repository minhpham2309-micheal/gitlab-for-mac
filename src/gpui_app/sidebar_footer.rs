use gpui_kit::{
    div, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use super::pajamas::{
    animated_icons::{AnimatedIconProps, GlAnimatedSidebarIcon},
    components::{GlButton, GlButtonCategory, GlButtonSize, GlNavItem, NavItemColors},
    foundations::GlIconSize,
    tokens::ActivePajamasTokens as _,
};
use super::pajamas_theme::apply_theme_from_prefs;
use super::state::AppState;

pub fn render_sidebar_footer(
    state: &Entity<AppState>,
    collapsed: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    let nav = NavItemColors::resolve(dark);
    let border = t.border_subtle.hsla();
    let toggle_st = state.clone();
    let theme_st = state.clone();
    let theme_label = if dark { "Switch to light theme" } else { "Switch to dark theme" };
    let theme_btn = GlButton::new("toggle-theme")
        .category(GlButtonCategory::Tertiary)
        .size(GlButtonSize::Small)
        .icon(if dark { "sun" } else { "moon" })
        .tooltip(theme_label)
        .aria_label(theme_label)
        .on_click(move |_, _, cx| {
            let prefs = theme_st.update(cx, |s, cx| s.toggle_theme(cx));
            apply_theme_from_prefs(&prefs, cx);
        })
        .render_focusable(window, cx);

    let base = div()
        .id("sidebar-footer-controls")
        .w_full()
        .pt_2()
        .border_t_1()
        .border_color(border)
        .flex()
        .items_center();

    if collapsed {
        return base
            .flex_col()
            .gap_1p5()
            .child(theme_btn)
            .child(
                GlButton::new("collapse")
                    .category(GlButtonCategory::Tertiary)
                    .size(GlButtonSize::Small)
                    .icon("sidebar")
                    .tooltip("Expand sidebar")
                    .aria_label("Expand sidebar")
                    .on_click(move |_, _, cx| toggle_st.update(cx, |s, cx| s.toggle_sidebar(cx)))
                    .render_focusable(window, cx),
            )
            .test_support()
            .into_any_element();
    }

    let sb_icon = GlAnimatedSidebarIcon::new(
        AnimatedIconProps::new("left-sidebar-collapse-ico", !collapsed)
            .size(GlIconSize::Px16)
            .color(nav.icon),
    )
    .render(window, cx);

    let collapse_item = GlNavItem::new("sidebar-collapse-button", "Collapse sidebar")
        .left_slot(sb_icon)
        .on_activate(move |_, cx| toggle_st.update(cx, |s, cx| s.toggle_sidebar(cx)))
        .render(window, cx);

    base.justify_between()
        .gap_2()
        .child(div().flex_1().min_w_0().child(collapse_item))
        .child(theme_btn)
        .test_support()
        .into_any_element()
}
