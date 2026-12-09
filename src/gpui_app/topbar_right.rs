use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
        Icon, Sizable as _,
    },
    div, px, AnyElement, App, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::nav::Screen;

use super::avatar::render_avatar;
use super::pajamas::{
    components::{GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize, GlTooltip},
    foundations::{BorderRadius, TypeScale},
    loading::{render_app_spinner_colored, GlLoadingSize},
    tokens::ActivePajamasTokens as _,
};
use super::safe_url::safe_open_url;
use super::state::{AppState, ScreenCommand};

#[allow(clippy::too_many_arguments)]
fn count_pill(
    id: &'static str,
    icon_name: &'static str,
    tip: &'static str,
    count: Option<u32>,
    disabled: bool,
    target: Screen,
    state: Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let label = count.map(|n| if n > 99 { "99+".into() } else { n.to_string() }).unwrap_or_else(|| "0".into());
    GlButton::new(id)
        .category(GlButtonCategory::Tertiary)
        .size(GlButtonSize::Small)
        .icon(icon_name)
        .label(label)
        .tooltip(tip)
        .aria_label(tip)
        .disabled(disabled)
        .on_click(move |_, _, cx| state.update(cx, |s, cx| s.set_screen(target, cx)))
        .render_focusable(window, cx)
}

pub fn render_top_bar_right(
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let st = state.read(cx);
    let tab = st.active_tab();
    let has_project = tab.project.is_some();
    let project_web = tab.project.as_ref().map(|p| p.web_url.clone());
    let (issues_count, mrs_count, todos_count) = (tab.counts.open_issues, tab.counts.open_mrs, st.todos_count);
    let client = st.gitlab.clone();
    let spinner_style = st.prefs.spinner_style();
    let user_avatar = st.current_user.as_ref().and_then(|u| u.avatar_url.clone());
    let user_label = st
        .current_user
        .as_ref()
        .map(|u| u.username.clone())
        .or_else(|| st.active_host.as_ref().and_then(|h| h.user.clone()))
        .unwrap_or_else(|| "U".into());
    let active_host_label = st
        .active_host
        .as_ref()
        .map(|h| h.hostname.clone())
        .unwrap_or_else(|| "No host".into());
    let perms = tab.project_permissions;
    let show_update = st.update.should_show_topbar_pill(st.prefs.dismissed_update_version.as_deref());
    let update_label = st.update.topbar_label();
    let update_busy = st.update.is_busy();

    let plus_state = state.clone();
    let web_for_issue = project_web;
    let plus_btn = div()
        .id("topbar-quick-plus-tip")
        .tooltip(|w, cx| GlTooltip::new("Create new").build(w, cx))
        .child(
            Button::new("topbar-quick-plus")
                .ghost()
                .xsmall()
                .accessibility_label("Create new")
                .icon(Icon::empty().path("pajamas/icons/plus.svg").size_3p5())
                .dropdown_menu(move |mut menu, _, _| {
                    let st_tab = plus_state.clone();
                    menu = menu.item(PopupMenuItem::new("New tab (⌘T)").on_click(move |_, _, cx| {
                        st_tab.update(cx, |s, cx| { s.open_new_tab(cx); });
                    }));
                    let st_proj = plus_state.clone();
                    menu = menu.item(PopupMenuItem::new("Switch project (⌘P)").on_click(move |_, _, cx| {
                        st_proj.update(cx, |s, cx| s.set_screen(Screen::Projects, cx));
                    }));
                    if let Some(web) = web_for_issue.clone() {
                        if perms.can_run_pipelines() {
                            let st_run = plus_state.clone();
                            menu = menu.item(PopupMenuItem::new("Run pipeline").on_click(move |_, _, cx| {
                                st_run.update(cx, |s, cx| {
                                    s.set_screen(Screen::Pipelines, cx);
                                    s.dispatch_command(ScreenCommand::RunPipeline, cx);
                                });
                            }));
                        }
                        if perms.can_create_mr() {
                            let mr_url = format!("{}/-/merge_requests/new", web.trim_end_matches('/'));
                            menu = menu.item(PopupMenuItem::new("New merge request (Web)").on_click(move |_, _, _| {
                                let _ = safe_open_url(&mr_url);
                            }));
                        }
                        if perms.can_create_issue() {
                            let issue_url = format!("{}/-/issues/new", web.trim_end_matches('/'));
                            menu = menu.item(PopupMenuItem::new("New issue (Web)").on_click(move |_, _, _| {
                                let _ = safe_open_url(&issue_url);
                            }));
                        }
                    }
                    menu
                }),
        );

    let refresh_state = state.clone();
    let refresh_btn = GlButton::new("topbar-refresh")
        .category(GlButtonCategory::Tertiary)
        .size(GlButtonSize::Small)
        .icon("retry")
        .tooltip("Refresh view (⌘R)")
        .aria_label("Refresh view")
        .on_click(move |_, _, cx| {
            refresh_state.update(cx, |s, cx| s.dispatch_command(ScreenCommand::Refresh, cx));
        })
        .render_focusable(window, cx);

    let account_state = state.clone();
    let account_header = format!("@{user_label} · {active_host_label}");
    let account_tip: SharedString = account_header.clone().into();
    let avatar_el = render_avatar(user_avatar.as_deref(), &user_label, px(32.), client.as_ref(), cx);
    let avatar_btn = div()
        .id("topbar-user-avatar-tip")
        .tooltip(move |w, cx| GlTooltip::new(account_tip.clone()).build(w, cx))
        .child(
            Button::new("topbar-user-avatar")
                .ghost()
                .accessibility_label(account_header.clone())
                .rounded(BorderRadius::Full.px())
                .p_0()
                .w(px(32.))
                .h(px(32.))
                .child(avatar_el)
                .dropdown_menu(move |menu, _, _| {
                    let (st_pref, st_upd, st_add, st_out) = (
                        account_state.clone(), account_state.clone(), account_state.clone(), account_state.clone(),
                    );
                    menu.item(PopupMenuItem::label(account_header.clone()))
                        .item(PopupMenuItem::separator())
                        .item(PopupMenuItem::new("Preferences (⌘,)").on_click(move |_, _, cx| {
                            st_pref.update(cx, |s, cx| s.set_screen(Screen::Preferences, cx));
                        }))
                        .item(PopupMenuItem::new("Check for updates").on_click(move |_, _, cx| {
                            st_upd.update(cx, |s, cx| {
                                s.open_update_modal(cx);
                                s.check_for_updates(true, cx);
                            });
                        }))
                        .item(PopupMenuItem::new("Add / Switch account…").on_click(move |_, _, cx| {
                            st_add.update(cx, |s, cx| s.open_add_account(cx));
                        }))
                        .item(PopupMenuItem::separator())
                        .item(PopupMenuItem::new("Sign out").on_click(move |_, _, cx| {
                            st_out.update(cx, |s, cx| s.sign_out(false, cx));
                        }))
                }),
        );

    let update_pill = if show_update
        && let Some(label) = update_label
    {
        let upd_state = state.clone();
        if update_busy {
            let colors = GlBadgeVariant::Info.colors(cx.pajamas_is_dark());
            Some(
                div()
                    .id("topbar-update-pill")
                    .role(Role::Button)
                    .h(px(22.))
                    .px_2()
                    .rounded(BorderRadius::Full.px())
                    .bg(colors.bg)
                    .text_size(TypeScale::S100.px())
                    .text_color(colors.fg)
                    .flex()
                    .items_center()
                    .gap_1()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                    .tooltip(|w, cx| GlTooltip::new("Software update in progress").build(w, cx))
                    .hover(move |s| s.bg(colors.bg_hover))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        upd_state.update(cx, |s, cx| s.open_update_modal(cx));
                    })
                    .child(render_app_spinner_colored("topbar-update-spin", GlLoadingSize::Sm, spinner_style, colors.icon, cx))
                    .child(SharedString::from(label))
                    .test_support()
                    .into_any_element(),
            )
        } else {
            Some(
                GlBadge::new("topbar-update-pill")
                    .icon("rocket")
                    .label(label)
                    .variant(GlBadgeVariant::Success)
                    .tooltip("Open software update")
                    .on_click(move |_, _, cx| upd_state.update(cx, |s, cx| s.open_update_modal(cx)))
                    .render_focusable(window, cx),
            )
        }
    } else {
        None
    };

    let divider = div().w(px(1.)).h(px(20.)).mx_1().bg(cx.pajamas().border_strong.hsla());
    let issues_pill = count_pill("top-issues", "work-items", "Work items", issues_count, !has_project, Screen::Issues, state.clone(), window, cx);
    let mrs_pill = count_pill("top-mrs", "merge-request", "Merge requests", mrs_count, !has_project, Screen::MergeRequests, state.clone(), window, cx);
    let todos_pill = count_pill("top-todos", "todo-done", "To-Do List", todos_count, false, Screen::Todos, state.clone(), window, cx);

    div()
        .flex()
        .items_center()
        .gap_1()
        .flex_shrink_0()
        .children(update_pill)
        .child(plus_btn)
        .child(divider)
        .child(issues_pill)
        .child(mrs_pill)
        .child(todos_pill)
        .child(refresh_btn)
        .child(avatar_btn)
}
