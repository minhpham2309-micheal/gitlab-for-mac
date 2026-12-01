use gpui_kit::{
    base::StyledExt as _,
    component::{tooltip::Tooltip, ActiveTheme as _, Icon, IconName},
    div, prelude::FluentBuilder as _, px, App, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _,
};

use crate::nav::{Screen, SidebarSection};

use super::avatar::render_entity_avatar;
use super::safe_url::safe_open_url;
use super::state::AppState;

pub fn build_web_section_url(web_url: &str, default_branch: &str, section: SidebarSection) -> Option<String> {
    let subpath = section.web_subpath(default_branch)?;
    Some(format!("{}{subpath}", web_url.trim_end_matches('/')))
}

pub fn render_project_card(state: &Entity<AppState>, collapsed: bool, cx: &mut App) -> impl IntoElement {
    let st = state.read(cx);
    let tab = st.active_tab();
    let active_overview = tab.screen == Screen::ProjectOverview;
    let client = st.gitlab.clone();
    let project = tab.project.clone();
    let name = project.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "Select project…".into());
    let av_url = project.as_ref().and_then(|p| p.avatar_url.clone());
    let has_proj = project.is_some();

    let av_size = if collapsed { px(24.) } else { px(26.) };
    let av = div()
        .id("sidebar-project-avatar")
        .flex_shrink_0()
        .child(render_entity_avatar(av_url.as_deref(), &name, av_size, client.as_ref(), cx))
        .test_support();
    let theme = cx.theme();
    let click_state = state.clone();
    let tooltip_name: SharedString = name.clone().into();
    let resting_bg = if active_overview {
        theme.sidebar_accent
    } else {
        gpui_kit::transparent_black()
    };
    let fg = if active_overview { theme.sidebar_accent_foreground } else { theme.sidebar_foreground };

    let card = div()
        .id("sidebar-project-card")
        .w_full()
        .rounded_md()
        .cursor_pointer()
        .bg(resting_bg)
        .text_color(fg)
        .hover(|s| s.bg(theme.sidebar_accent).text_color(theme.sidebar_accent_foreground))
        .flex()
        .items_center()
        .when(collapsed, |el| {
            el.h(px(32.)).justify_center().tooltip(move |w, cx| Tooltip::new(tooltip_name.clone()).build(w, cx))
        })
        .when(!collapsed, |el| el.px_2().py_1p5().gap_2())
        .on_click(move |_, _, cx| {
            click_state.update(cx, |s, cx| {
                s.set_screen(if has_proj { Screen::ProjectOverview } else { Screen::Projects }, cx);
            });
        })
        .child(av)
        .when(!collapsed, |el| {
            el.child(div().flex_1().min_w_0().text_xs().font_semibold().line_clamp(2).child(name))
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
        .child(div().px_2().text_xs().font_semibold().text_color(theme.foreground).child(if has_proj { "Project" } else { "Your work" }))
        .child(card)
        .into_any_element()
}

pub fn render_pinned_section(state: &Entity<AppState>, collapsed: bool, cx: &App) -> impl IntoElement {
    let st = state.read(cx);
    let tab = st.active_tab();
    let theme = cx.theme();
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
        .border_color(theme.sidebar_border.opacity(0.6))
        .child(
            div()
                .id("sidebar-pinned-toggle")
                .w_full()
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|s| s.bg(theme.sidebar_accent))
                .flex()
                .items_center()
                .justify_between()
                .on_click(move |_, _, cx| toggle_st.update(cx, |s, cx| s.toggle_pinned(cx)))
                .child(div().text_xs().text_color(theme.muted_foreground).child("Pinned"))
                .child(
                    Icon::new(if open { IconName::ChevronDown } else { IconName::ChevronRight })
                        .size_3()
                        .text_color(theme.muted_foreground),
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
            let is_active = active == screen;
            let label_fg = if has_proj { theme.sidebar_foreground } else { theme.muted_foreground.opacity(0.5) };
            box_el = box_el.child(
                div()
                    .id(SharedString::from(format!("pinned-{}", screen.key())))
                    .relative()
                    .w_full()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .bg(if is_active { theme.sidebar_accent } else { gpui_kit::transparent_black() })
                    .when(has_proj, |s| {
                        s.cursor_pointer()
                            .hover(|h| h.bg(theme.sidebar_accent))
                            .on_click(move |_, _, cx| click_st.update(cx, |s, cx| s.set_screen(screen, cx)))
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .children(is_active.then(|| {
                        div()
                            .absolute()
                            .left_0()
                            .top(px(4.))
                            .bottom(px(4.))
                            .w(px(2.5))
                            .rounded_full()
                            .bg(theme.sidebar_primary)
                    }))
                    .child(
                        div()
                            .text_xs()
                            .when(is_active, |d| d.font_semibold())
                            .text_color(if is_active { theme.sidebar_accent_foreground } else { label_fg })
                            .child(screen.label()),
                    )
                    .child(div().text_xs().text_color(theme.muted_foreground).child(cnt.to_string()))
                    .test_support(),
            );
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
        for sec in [SidebarSection::Manage, SidebarSection::Secure, SidebarSection::Operate, SidebarSection::Monitor, SidebarSection::Analyze] {
            let url = build_web_section_url("https://gl.example.com/team/app/", "main", sec).unwrap();
            assert!(validate_open_url(&url).is_ok(), "invalid url {url}");
            assert!(url.starts_with("https://gl.example.com/team/app/-/"));
        }
    }
}
