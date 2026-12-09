use gpui_kit::{
    component::{
        sidebar::{Sidebar, SidebarCollapsible, SidebarGroup, SidebarMenu, SidebarMenuItem},
        Icon,
    },
    div, prelude::FluentBuilder as _, px, App, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::nav::{Screen, SidebarSection};

use super::pajamas::{
    components::{GlBadge, GlBadgeVariant},
    foundations::{GlIcon, GlIconSize, TypeScale},
    tokens::ActivePajamasTokens as _,
};
use super::sidebar_footer::render_sidebar_footer;
use super::sidebar_project_card::{open_web_section, render_pinned_section, render_project_card};
use super::state::AppState;

pub(crate) fn screen_icon_name(screen: Screen) -> &'static str {
    match screen {
        Screen::Projects => "project",
        Screen::Groups => "group",
        Screen::ProjectOverview => "overview",
        Screen::Activity => "history",
        Screen::Members => "users",
        Screen::Labels => "labels",
        Screen::Repository => "folder-o",
        Screen::Todos => "todo-done",
        Screen::Issues => "work-items",
        Screen::MergeRequests => "merge-request",
        Screen::Branches => "branch",
        Screen::Tags => "tag",
        Screen::Commits => "commit",
        Screen::Search => "search",
        Screen::Pipelines => "rocket",
        Screen::Schedules => "calendar",
        Screen::Runners => "runners",
        Screen::Releases => "release",
        Screen::Console => "terminal",
        Screen::Preferences => "settings",
    }
}

fn pajamas_icon(name: &'static str) -> Icon {
    Icon::empty().path(format!("pajamas/icons/{name}.svg"))
}

fn section_icon(section: SidebarSection) -> Icon {
    let name = match section {
        SidebarSection::Manage => "user",
        SidebarSection::Plan => "planning",
        SidebarSection::Code => "code",
        SidebarSection::Build => "rocket",
        SidebarSection::Secure => "shield",
        SidebarSection::Deploy => "deployments",
        SidebarSection::Operate => "infrastructure",
        SidebarSection::Monitor => "monitor",
        SidebarSection::Analyze => "chart",
    };
    pajamas_icon(name)
}

fn attach_count(item: SidebarMenuItem, id: &'static str, count: Option<u32>) -> SidebarMenuItem {
    let Some(n) = count.filter(|&v| v > 0) else { return item; };
    let label = if n > 99 { "99+".to_string() } else { n.to_string() };
    item.suffix(move |_, cx| {
        GlBadge::new(id).label(label.clone()).variant(GlBadgeVariant::Neutral).render(cx)
    })
}

pub fn render_sidebar(state: &Entity<AppState>, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let st = state.read(cx);
    let tab = st.active_tab();
    let collapsed = st.sidebar_collapsed;
    let active_screen = tab.screen;
    let has_project = tab.project.is_some();
    let sidebar_w = st.prefs.sidebar_width() as f32;
    let (todos_n, issues_n, mrs_n, live_pipes) =
        (st.todos_count, tab.counts.open_issues, tab.counts.open_mrs, tab.counts.live_pipelines);
    let nav_open_bits = st.nav_open;

    let make_leaf = |screen: Screen, disabled: bool| {
        let entity = state.clone();
        let item = SidebarMenuItem::new(screen.label())
            .text_size(TypeScale::S300.px())
            .icon(pajamas_icon(screen_icon_name(screen)))
            .active(active_screen == screen)
            .disable(disabled)
            .on_click(move |_, _, cx| entity.update(cx, |s, cx| s.set_screen(screen, cx)));
        match screen {
            Screen::Todos => attach_count(item, "sb-cnt-todos", todos_n),
            Screen::Issues => attach_count(item, "sb-cnt-issues", issues_n),
            Screen::MergeRequests => attach_count(item, "sb-cnt-mrs", mrs_n),
            Screen::Pipelines if live_pipes > 0 => item.suffix(move |_, cx| {
                GlBadge::new("sb-live-pipes")
                    .icon("status_running")
                    .label(live_pipes.to_string())
                    .variant(GlBadgeVariant::Info)
                    .render(cx)
            }),
            _ => item,
        }
    };

    let mut project_menu = SidebarMenu::new();
    for section in SidebarSection::ALL {
        if let Some(native) = section.native() {
            let children = native.screens().iter().map(|&s| make_leaf(s, !has_project));
            let is_open = nav_open_bits & native.bit() != 0;
            project_menu = project_menu.child(
                SidebarMenuItem::new(section.label())
                    .text_size(TypeScale::S300.px())
                    .icon(section_icon(section))
                    .default_open(is_open)
                    .click_to_toggle(true)
                    .disable(!has_project)
                    .children(children),
            );
        } else {
            let web_st = state.clone();
            project_menu = project_menu.child(
                SidebarMenuItem::new(section.label())
                    .text_size(TypeScale::S300.px())
                    .icon(section_icon(section))
                    .disable(!has_project)
                    .suffix(|_, cx| {
                        GlIcon::new("external-link")
                            .size(GlIconSize::Px12)
                            .color(cx.pajamas().icon_subtle.hsla())
                            .build(cx)
                    })
                    .on_click(move |_, _, cx| open_web_section(&web_st, section, cx)),
            );
        }
    }

    let border = cx.pajamas().border_subtle.hsla();
    let project_card = render_project_card(state, collapsed, cx);
    let pinned = (!collapsed).then(|| render_pinned_section(state, false, window, cx));
    let header = div()
        .id("sidebar-header-content")
        .w_full()
        .flex()
        .flex_col()
        .when(collapsed, |el| el.items_center().pb_2().border_b_1().border_color(border))
        .child(project_card)
        .when(!collapsed, |el| el.gap_2().children(pinned))
        .test_support();

    let mut tools_menu = SidebarMenu::new()
        .child(make_leaf(Screen::Projects, false))
        .child(make_leaf(Screen::Groups, false))
        .child(make_leaf(Screen::Console, false))
        .child(make_leaf(Screen::Preferences, false));
    if collapsed {
        tools_menu = tools_menu.mt_2().pt_2().border_t_1().border_color(border);
    }

    Sidebar::new("glab-super-sidebar")
        .bg(gpui_kit::transparent_black())
        .border_r_0()
        .w(px(sidebar_w))
        .collapsible(SidebarCollapsible::Icon)
        .collapsed(collapsed)
        .header(header)
        .footer(render_sidebar_footer(state, collapsed, window, cx))
        .child(SidebarGroup::new("").child(project_menu))
        .child(SidebarGroup::new("Tools").child(tools_menu))
}
