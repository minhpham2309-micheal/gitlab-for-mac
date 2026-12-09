use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
        Icon, Sizable as _, TitleBar,
    },
    div, px, App, Entity, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    Role, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::nav::Screen;

use super::actions::TogglePalette;
use super::pajamas::{
    components::{GlButton, GlButtonCategory, GlButtonSize, GlTooltip},
    foundations::{BorderRadius, GlIcon, GlIconSize, GlLogo, TypeScale},
    loading::{render_app_spinner, GlLoadingSize},
    tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _},
};
use super::state::AppState;
use super::topbar_right::render_top_bar_right;

pub fn render_top_bar(
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let st = state.read(cx);
    let active_host = st
        .active_host
        .as_ref()
        .map(|h| h.hostname.clone())
        .unwrap_or_else(|| "No host".into());
    let hosts: Vec<String> = st.hosts.iter().map(|h| h.hostname.clone()).collect();
    let busy = st.is_busy();
    let spinner_style = st.prefs.spinner_style();
    let can_back = st.can_go_back();
    let can_fwd = st.can_go_forward();
    let right = render_top_bar_right(state, window, cx);
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    let hover_bg = require_token_color(k::ACTION_NEUTRAL_BACKGROUND_COLOR_HOVER, dark);
    let ctrl_hover = require_token_color(k::CONTROL_BORDER_COLOR_HOVER, dark);

    let host_state = state.clone();
    let active_cmp = active_host.clone();
    let host_dropdown = Button::new("topbar-host-select")
        .ghost()
        .xsmall()
        .label(active_host)
        .icon(Icon::empty().path("pajamas/icons/earth.svg").size_3p5())
        .dropdown_menu(move |mut menu, _, _| {
            for hostname in &hosts {
                let h = hostname.clone();
                let entity = host_state.clone();
                let is_active = *hostname == active_cmp;
                menu = menu.item(
                    PopupMenuItem::new(hostname.clone())
                        .checked(is_active)
                        .on_click(move |_, _, cx| entity.update(cx, |s, cx| s.select_host(&h, cx))),
                );
            }
            menu
        });

    let logo_state = state.clone();
    let logo_btn = div()
        .id("topbar-tanuki-home")
        .role(Role::Button)
        .aria_label("Homepage")
        .flex()
        .items_center()
        .justify_center()
        .px_1()
        .py_0p5()
        .rounded(BorderRadius::Lg.px())
        .cursor_pointer()
        .tooltip(|w, cx| GlTooltip::new("Home").build(w, cx))
        .hover(move |s| s.bg(hover_bg))
        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            logo_state.update(cx, |s, cx| {
                let target = if s.active_tab().project.is_some() { Screen::ProjectOverview } else { Screen::Projects };
                s.set_screen(target, cx);
            });
        })
        .child(GlLogo::gitlab().size(20.0).build(cx))
        .test_support();

    let back_state = state.clone();
    let back_btn = GlButton::new("topbar-nav-back")
        .category(GlButtonCategory::Tertiary)
        .size(GlButtonSize::Small)
        .disabled(!can_back)
        .icon("arrow-left")
        .tooltip("Go back (⌘[)")
        .aria_label("Go back")
        .on_click(move |_, _, cx| back_state.update(cx, |s, cx| s.go_back(cx)))
        .render_focusable(window, cx);

    let fwd_state = state.clone();
    let fwd_btn = GlButton::new("topbar-nav-forward")
        .category(GlButtonCategory::Tertiary)
        .size(GlButtonSize::Small)
        .disabled(!can_fwd)
        .icon("arrow-right")
        .tooltip("Go forward (⌘])")
        .aria_label("Go forward")
        .on_click(move |_, _, cx| fwd_state.update(cx, |s, cx| s.go_forward(cx)))
        .render_focusable(window, cx);

    let search_bar = div()
        .id("topbar-global-search")
        .role(Role::Button)
        .aria_label("Search or go to…")
        .flex_1()
        .max_w(px(480.))
        .min_w(px(180.))
        .h(px(28.))
        .px_3()
        .rounded(BorderRadius::Full.px())
        .border_1()
        .border_color(t.control_border.hsla())
        .bg(t.bg_default.hsla())
        .hover(move |s| s.border_color(ctrl_hover))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
        .on_click(|_, window, cx| {
            cx.stop_propagation();
            window.dispatch_action(Box::new(TogglePalette), cx);
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .child(GlIcon::new("search").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
                .child(div().text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).truncate().child("Search or go to…")),
        )
        .child(
            div()
                .px_1p5()
                .py(px(1.))
                .rounded(BorderRadius::Md.px())
                .bg(t.bg_subtle.hsla())
                .border_1()
                .border_color(t.border_default.hsla())
                .text_size(TypeScale::S100.px())
                .text_color(t.text_subtle.hsla())
                .child("/"),
        )
        .test_support();

    TitleBar::new()
        .bg(gpui_kit::transparent_black())
        .border_b_0()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .pr_3()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .flex_shrink_0()
                        .child(logo_btn)
                        .child(div().flex().items_center().gap_0p5().child(back_btn).child(fwd_btn))
                        .child(host_dropdown)
                        .children(busy.then(|| render_app_spinner("topbar-busy-spin", GlLoadingSize::Sm, spinner_style, cx))),
                )
                .child(search_bar)
                .child(right),
        )
}
