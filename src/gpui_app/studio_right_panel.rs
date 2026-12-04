use gpui_kit::{
    base::StyledExt as _,
    component::{
        button::{Button, ButtonVariants as _},
        ActiveTheme as _, Icon, IconName, Sizable as _,
    },
    div, prelude::FluentBuilder as _, px, App, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::nav::Screen;

use super::actions::{OpenFindFile, RefreshScreen, TogglePalette};
use super::avatar::render_entity_avatar;
use super::pajamas::motion::{presets::enter_fade_slide_x, DurationToken};
use super::pajamas_theme::{status_color, studio_panel_border, STUDIO_PANEL_RADIUS};
use super::safe_url::safe_open_url;
use super::state::AppState;

pub const STUDIO_RIGHT_PANEL_WIDTH: f32 = 300.0;

#[allow(clippy::too_many_arguments)]
fn metric_tile(
    id: &'static str,
    label: &'static str,
    value: String,
    accent: Option<gpui_kit::Hsla>,
    disabled: bool,
    target: Screen,
    state: Entity<AppState>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id(id)
        .flex_1().min_w_0().p_2p5().rounded_md()
        .border_1().border_color(theme.border.opacity(0.65)).bg(theme.list_head)
        .flex().flex_col().gap_0p5()
        .when(!disabled, |d| {
            d.cursor_pointer().hover(|h| h.bg(theme.secondary_hover))
                .on_click(move |_, _, cx| state.update(cx, |s, cx| s.set_screen(target, cx)))
        })
        .child(div().text_xs().text_color(theme.muted_foreground).child(label))
        .child(
            div().text_base().font_semibold()
                .text_color(accent.unwrap_or(if disabled { theme.muted_foreground } else { theme.foreground }))
                .child(SharedString::from(value)),
        )
        .test_support()
}

fn quick_action_row(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    shortcut: &'static str,
    disabled: bool,
    cx: &App,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id(id)
        .w_full().px_2().py_1p5().rounded_md()
        .flex().items_center().justify_between().gap_2()
        .text_xs()
        .text_color(if disabled { theme.muted_foreground.opacity(0.5) } else { theme.foreground })
        .when(!disabled, |d| {
            d.cursor_pointer().hover(|h| h.bg(theme.secondary_hover))
                .on_click(move |_, w, cx| on_click(w, cx))
        })
        .child(div().flex().items_center().gap_2().child(icon.size_3p5().text_color(theme.muted_foreground)).child(label))
        .when(!shortcut.is_empty(), |d| {
            d.child(div().text_xs().text_color(theme.muted_foreground).child(shortcut))
        })
        .test_support()
}

/// Floating Studio right-side workspace panel (`300px`, rounded `12px`).
pub fn render_studio_right_panel<F: Fn(&mut Window, &mut App) + 'static>(
    state: &Entity<AppState>,
    on_close: F,
    cx: &mut App,
) -> impl IntoElement + use<F> {
    let (project, counts, todos, host, user, web_url, client) = {
        let st = state.read(cx);
        let tab = st.active_tab();
        (
            tab.project.clone(), tab.counts.clone(), st.todos_count,
            st.active_host.as_ref().map(|h| h.hostname.clone()).unwrap_or_else(|| "No host".into()),
            st.current_user.as_ref().map(|u| u.username.clone())
                .or_else(|| st.active_host.as_ref().and_then(|h| h.user.clone()))
                .unwrap_or_else(|| "signed in".into()),
            tab.summary.active_web_url.clone(), st.gitlab.clone(),
        )
    };
    let avatar = project.as_ref().map(|p| render_entity_avatar(p.avatar_url.as_deref(), &p.name, px(28.), client.as_ref(), cx));
    let theme = cx.theme();
    let (dark, panel_bg, border, has_proj) = (theme.is_dark(), theme.background, studio_panel_border(theme.is_dark()), project.is_some());

    let project_card = if let (Some(proj), Some(avatar)) = (project, avatar) {
        let branch = proj.default_branch.unwrap_or_else(|| "main".into());
        div()
            .p_3().rounded_md().border_1().border_color(theme.border.opacity(0.7)).bg(theme.list_head)
            .flex().flex_col().gap_2()
            .child(
                div().flex().items_center().gap_2().min_w_0().child(avatar).child(
                    div().flex_1().min_w_0().flex().flex_col()
                        .child(div().text_xs().font_semibold().text_color(theme.foreground).truncate().child(proj.name))
                        .child(div().text_xs().text_color(theme.muted_foreground).truncate().child(proj.path_with_namespace)),
                ),
            )
            .child(
                div().flex().items_center().gap_2().text_xs().text_color(theme.muted_foreground)
                    .child(div().px_1p5().py(px(1.)).rounded_sm().bg(theme.secondary).child(branch))
                    .child(format!("★ {}", proj.star_count)),
            )
            .into_any_element()
    } else {
        let switch_st = state.clone();
        div()
            .p_3().rounded_md().border_1().border_color(theme.border.opacity(0.7)).bg(theme.list_head)
            .flex().items_center().justify_between().gap_2()
            .child(div().text_xs().text_color(theme.muted_foreground).child("No active project"))
            .child(
                Button::new("right-panel-browse-projects").outline().xsmall().label("Browse")
                    .on_click(move |_, _, cx| switch_st.update(cx, |s, cx| s.set_screen(Screen::Projects, cx))),
            )
            .into_any_element()
    };

    let fmt_opt = |v: Option<u32>| v.map(|n| n.to_string()).unwrap_or_else(|| "—".into());
    let live_accent = (counts.live_pipelines > 0).then(|| status_color("running", dark));
    let console_st = state.clone();
    let web_action = web_url.map(|url| {
        let st = state.clone();
        quick_action_row("right-panel-open-web", Icon::new(IconName::ExternalLink), "Open in GitLab Web", "", false, cx, move |_, cx| {
            let msg = match safe_open_url(&url) { Ok(m) | Err(m) => m };
            st.update(cx, |s, cx| s.set_status(msg, cx));
        })
    });

    div()
        .id("studio-right-panel").w(px(STUDIO_RIGHT_PANEL_WIDTH)).h_full().flex_shrink_0()
        .rounded(px(STUDIO_PANEL_RADIUS)).border_1().border_color(border).bg(panel_bg).overflow_hidden().flex().flex_col()
        .child(enter_fade_slide_x(
            "studio-right-panel-enter",
            div().relative().size_full().flex().flex_col()
                .child(
                    div().h(px(36.)).px_3().flex_shrink_0().border_b_1().border_color(border.opacity(0.7))
                        .flex().items_center().justify_between()
                        .child(div().text_xs().font_semibold().text_color(theme.foreground).child("Workspace"))
                        .child(
                            Button::new("studio-right-panel-close").ghost().xsmall()
                                .icon(Icon::new(IconName::Close).size_3p5())
                                .on_click(move |_, w, cx| on_close(w, cx)),
                        ),
                )
                .child(
                    div().id("studio-right-panel-body").flex_1().min_h_0().overflow_y_scroll()
                        .p_3().flex().flex_col().gap_3()
                        .child(project_card)
                        .child(
                            div().flex().flex_col().gap_1p5()
                                .child(div().text_xs().font_semibold().text_color(theme.muted_foreground).child("Activity"))
                                .child(
                                    div().flex().gap_1p5()
                                        .child(metric_tile("rp-metric-issues", "Issues", fmt_opt(counts.open_issues), None, !has_proj, Screen::Issues, state.clone(), cx))
                                        .child(metric_tile("rp-metric-mrs", "Merge requests", fmt_opt(counts.open_mrs), None, !has_proj, Screen::MergeRequests, state.clone(), cx)),
                                )
                                .child(
                                    div().flex().gap_1p5()
                                        .child(metric_tile("rp-metric-todos", "To-Dos", fmt_opt(todos), None, false, Screen::Todos, state.clone(), cx))
                                        .child(metric_tile("rp-metric-pipes", "Live pipelines", counts.live_pipelines.to_string(), live_accent, !has_proj, Screen::Pipelines, state.clone(), cx)),
                                ),
                        )
                        .child(
                            div().flex().flex_col().gap_1()
                                .child(div().text_xs().font_semibold().text_color(theme.muted_foreground).child("Quick actions"))
                                .child(quick_action_row("rp-act-palette", Icon::new(IconName::Search), "Command palette", "⌘K", false, cx, |w, cx| w.dispatch_action(Box::new(TogglePalette), cx)))
                                .child(quick_action_row("rp-act-find", Icon::new(IconName::FileText), "Find file", "⌘O", !has_proj, cx, |w, cx| w.dispatch_action(Box::new(OpenFindFile), cx)))
                                .child(quick_action_row("rp-act-refresh", Icon::new(IconName::RefreshCw), "Refresh view", "⌘R", false, cx, |w, cx| w.dispatch_action(Box::new(RefreshScreen), cx)))
                                .child(quick_action_row("rp-act-console", Icon::empty().path("icons/glab-terminal.svg"), "glab Console", "", false, cx, move |_, cx| console_st.update(cx, |s, cx| s.set_screen(Screen::Console, cx))))
                                .children(web_action),
                        ),
                )
                .child(
                    div().px_3().py_2().flex_shrink_0().border_t_1().border_color(border.opacity(0.6))
                        .flex().items_center().justify_between().gap_2().text_xs().text_color(theme.muted_foreground)
                        .child(div().truncate().child(format!("@{user}")))
                        .child(div().font_family(theme.mono_font_family.clone()).truncate().child(host)),
                ),
            24.0,
            DurationToken::Medium,
            cx,
        ))
        .test_support()
}
