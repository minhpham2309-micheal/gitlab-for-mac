use gpui_kit::{
    div, prelude::FluentBuilder as _, px, App, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::nav::{Screen, SidebarSection};

use super::avatar::render_entity_avatar;
use super::pajamas::{
    components::{GlBadgeVariant, GlNavItem, GlTooltip, NavItemColors},
    foundations::{BorderRadius, FontWeightToken, GlIcon, GlIconSize, TypeScale},
    tokens::ActivePajamasTokens as _,
};
use super::safe_url::safe_open_url;
use super::sidebar::screen_icon_name;
use super::state::AppState;

pub fn build_web_section_url(web_url: &str, default_branch: &str, section: SidebarSection) -> Option<String> {
    let subpath = section.web_subpath(default_branch)?;
    Some(format!("{}{subpath}", web_url.trim_end_matches('/')))
}

pub fn render_project_card(state: &Entity<AppState>, collapsed: bool, cx: &mut App) -> impl IntoElement + use<> {
    let st = state.read(cx);
    let tab = st.active_tab();
    let active_overview = tab.screen == Screen::ProjectOverview;
    let client = st.gitlab.clone();
    let project = tab.project.clone();
    let name = project.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "Select project…".into());
    let av_url = project.as_ref().and_then(|p| p.avatar_url.clone());
    let has_proj = project.is_some();

    let av = div()
        .id("sidebar-project-avatar")
        .flex_shrink_0()
        .child(render_entity_avatar(av_url.as_deref(), &name, px(24.), client.as_ref(), cx))
        .test_support();
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    let nav = NavItemColors::resolve(dark);
    let click_state = state.clone();
    let tooltip_name: SharedString = name.clone().into();
    let resting_bg = if active_overview { nav.active_bg } else { gpui_kit::transparent_black() };
    let fg = if active_overview { nav.active_text } else { nav.text };
    let hover_bg = if active_overview { nav.selected_hover_bg } else { nav.hover_bg };
    let hover_fg = if active_overview { nav.selected_hover_text } else { nav.hover_text };

    let card = div()
        .id("sidebar-project-card")
        .relative()
        .w_full()
        .rounded(BorderRadius::Lg.px())
        .cursor_pointer()
        .bg(resting_bg)
        .text_color(fg)
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .flex()
        .items_center()
        .when(collapsed, |el| {
            el.h(px(32.)).justify_center().tooltip(move |w, cx| GlTooltip::new(tooltip_name.clone()).build(w, cx))
        })
        .when(!collapsed, |el| el.px_2().py_1p5().gap_2())
        .when(active_overview && !collapsed, |el| {
            el.child(
                div()
                    .absolute()
                    .left(px(-8.))
                    .top(px(4.))
                    .bottom(px(4.))
                    .w(px(2.))
                    .rounded(BorderRadius::Full.px())
                    .bg(nav.indicator),
            )
        })
        .on_click(move |_, _, cx| {
            click_state.update(cx, |s, cx| {
                s.set_screen(if has_proj { Screen::ProjectOverview } else { Screen::Projects }, cx);
            });
        })
        .child(av)
        .when(!collapsed, |el| {
            el.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(TypeScale::S300.px())
                    .font_weight(FontWeightToken::Bold.weight())
                    .line_clamp(2)
                    .child(name),
            )
        })
        .test_support();

    if collapsed {
        return card.into_any_element();
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .px_2()
                .text_size(TypeScale::S100.px())
                .font_weight(FontWeightToken::Bold.weight())
                .text_color(t.text_strong.hsla())
                .child(if has_proj { "Project" } else { "Your work" }),
        )
        .child(card)
        .into_any_element()
}

pub fn render_pinned_section(
    state: &Entity<AppState>,
    collapsed: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let st = state.read(cx);
    let tab = st.active_tab();
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    let nav = NavItemColors::resolve(dark);
    let (open, has_proj, active, pinned) = (st.pinned_open, tab.project.is_some(), tab.screen, st.prefs.pinned());
    let (issues_n, mrs_n, todos_n) = (tab.counts.open_issues, tab.counts.open_mrs, st.todos_count);
    let toggle_st = state.clone();

    if collapsed {
        return div().into_any_element();
    }

    let mut box_el = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_0p5()
        .pb_2()
        .border_b_1()
        .border_color(t.border_subtle.hsla())
        .child(
            div()
                .id("sidebar-pinned-toggle")
                .w_full()
                .px_2()
                .py_1()
                .rounded(BorderRadius::Lg.px())
                .cursor_pointer()
                .hover(move |s| s.bg(nav.hover_bg))
                .flex()
                .items_center()
                .justify_between()
                .on_click(move |_, _, cx| toggle_st.update(cx, |s, cx| s.toggle_pinned(cx)))
                .child(div().text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).child("Pinned"))
                .child(
                    GlIcon::new(if open { "chevron-down" } else { "chevron-right" })
                        .size(GlIconSize::Px12)
                        .color(t.icon_subtle.hsla())
                        .build(cx),
                )
                .test_support(),
        );

    if open {
        for screen in pinned {
            let cnt = match screen {
                Screen::Issues => issues_n.unwrap_or(0),
                Screen::MergeRequests => mrs_n.unwrap_or(0),
                Screen::Todos => todos_n.unwrap_or(0),
                _ => 0,
            };
            let click_st = state.clone();
            let item = GlNavItem::new(SharedString::from(format!("pinned-{}", screen.key())), screen.label())
                .icon(screen_icon_name(screen))
                .active(active == screen)
                .disabled(!has_proj && screen != Screen::Todos)
                .badge(cnt.to_string(), GlBadgeVariant::Neutral)
                .on_activate(move |_, cx| click_st.update(cx, |s, cx| s.set_screen(screen, cx)))
                .render(window, cx);
            box_el = box_el.child(item);
        }
    }
    box_el.into_any_element()
}

pub fn open_web_section(state: &Entity<AppState>, section: SidebarSection, cx: &mut App) {
    let url = {
        let st = state.read(cx);
        st.active_tab().project.as_ref().and_then(|p| {
            let br = p.default_branch.as_deref().unwrap_or("main");
            build_web_section_url(&p.web_url, br, section)
        })
    };
    if let Some(url) = url {
        let msg = match safe_open_url(&url) {
            Ok(m) | Err(m) => m,
        };
        state.update(cx, |s, cx| s.set_status(msg, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpui_app::safe_url::validate_open_url;

    #[test]
    fn builds_valid_gitlab_web_urls_for_all_non_native_sections() {
        for sec in [SidebarSection::Secure, SidebarSection::Operate, SidebarSection::Monitor, SidebarSection::Analyze] {
            let url = build_web_section_url("https://gl.example.com/team/app/", "main", sec).unwrap();
            assert!(validate_open_url(&url).is_ok(), "invalid url {url}");
            assert!(url.starts_with("https://gl.example.com/team/app/-/"));
        }
    }
}
