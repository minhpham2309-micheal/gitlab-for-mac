use gpui_kit::{
    component::ActiveTheme as _,
    div, prelude::FluentBuilder as _, px, AnyElement, App, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::nav::Screen;

use super::actions::{OpenFindFile, RefreshScreen, TogglePalette};
use super::avatar::render_entity_avatar;
use super::pajamas::{
    components::{
        GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize, GlCard, GlCloseButton,
        GlNavItem,
    },
    foundations::{BorderRadius, FontWeightToken, GlIcon, GlIconSize, ShadowLevel, TypeScale},
    motion::{presets::enter_fade_slide_x, DurationToken},
    tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _},
};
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
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    let hover_bg = require_token_color(k::ACTION_NEUTRAL_BACKGROUND_COLOR_HOVER, dark);
    let val_fg = accent.unwrap_or(if disabled { t.text_disabled.hsla() } else { t.text_default.hsla() });
    div()
        .id(id)
        .flex_1().min_w_0().p_2p5().rounded(BorderRadius::Lg.px())
        .border_1().border_color(t.border_subtle.hsla()).bg(t.bg_subtle.hsla())
        .flex().flex_col().gap_0p5()
        .when(!disabled, |d| {
            d.cursor_pointer().hover(move |h| h.bg(hover_bg))
                .on_click(move |_, _, cx| state.update(cx, |s, cx| s.set_screen(target, cx)))
        })
        .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(label))
        .child(
            div().text_size(TypeScale::S500.px()).font_weight(FontWeightToken::Bold.weight())
                .text_color(val_fg)
                .child(SharedString::from(value)),
        )
        .test_support()
}

#[allow(clippy::too_many_arguments)]
fn quick_action_row(
    id: &'static str,
    icon_name: &'static str,
    label: &'static str,
    shortcut: &'static str,
    disabled: bool,
    window: &mut Window,
    cx: &mut App,
    on_activate: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let mut item = GlNavItem::new(id, label)
        .icon(icon_name)
        .disabled(disabled)
        .on_activate(on_activate);
    if !shortcut.is_empty() {
        let fg = cx.pajamas().text_subtle.hsla();
        item = item.right_slot(div().text_size(TypeScale::S100.px()).text_color(fg).child(shortcut));
    }
    item.render(window, cx)
}

/// Floating Studio right-side workspace panel (`300px`, rounded `16px`, `shadow-sm`).
pub fn render_studio_right_panel<F: Fn(&mut Window, &mut App) + 'static>(
    state: &Entity<AppState>,
    on_close: F,
    window: &mut Window,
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
    let avatar = project.as_ref().map(|p| render_entity_avatar(p.avatar_url.as_deref(), &p.name, px(24.), client.as_ref(), cx));
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    let mono = cx.theme().mono_font_family.clone();
    let (panel_bg, border, has_proj) = (t.bg_default.hsla(), studio_panel_border(dark), project.is_some());

    let project_card = if let (Some(proj), Some(avatar)) = (project, avatar) {
        let branch = proj.default_branch.unwrap_or_else(|| "main".into());
        GlCard::new()
            .id("rp-project-card")
            .child(
                div().flex().items_center().gap_2().min_w_0().child(avatar).child(
                    div().flex_1().min_w_0().flex().flex_col()
                        .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight()).text_color(t.text_default.hsla()).truncate().child(proj.name))
                        .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).truncate().child(proj.path_with_namespace)),
                ),
            )
            .child(
                div().flex().items_center().gap_2().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla())
                    .child(GlBadge::new("rp-branch-badge").icon("branch").label(branch).max_width(180.0).variant(GlBadgeVariant::Neutral).render(cx))
                    .child(
                        div().flex().items_center().gap_1()
                            .child(GlIcon::new("star").size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx))
                            .child(proj.star_count.to_string()),
                    ),
            )
            .render(cx)
    } else {
        let switch_st = state.clone();
        GlCard::new()
            .id("rp-empty-project-card")
            .child(
                div().flex().items_center().justify_between().gap_2()
                    .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child("No active project"))
                    .child(
                        GlButton::new("right-panel-browse-projects")
                            .category(GlButtonCategory::Secondary).size(GlButtonSize::Small).label("Browse")
                            .on_click(move |_, _, cx| switch_st.update(cx, |s, cx| s.set_screen(Screen::Projects, cx)))
                            .render_focusable(window, cx),
                    ),
            )
            .render(cx)
    };

    let fmt_opt = |v: Option<u32>| v.map(|n| n.to_string()).unwrap_or_else(|| "—".into());
    let live_accent = (counts.live_pipelines > 0).then(|| status_color("running", dark));
    let console_st = state.clone();
    let act_palette = quick_action_row("rp-act-palette", "search", "Command palette", "⌘K", false, window, cx, |w, cx| w.dispatch_action(Box::new(TogglePalette), cx));
    let act_find = quick_action_row("rp-act-find", "doc-code", "Find file", "⌘O", !has_proj, window, cx, |w, cx| w.dispatch_action(Box::new(OpenFindFile), cx));
    let act_refresh = quick_action_row("rp-act-refresh", "retry", "Refresh view", "⌘R", false, window, cx, |w, cx| w.dispatch_action(Box::new(RefreshScreen), cx));
    let act_console = quick_action_row("rp-act-console", "terminal", "glab Console", "", false, window, cx, move |_, cx| console_st.update(cx, |s, cx| s.set_screen(Screen::Console, cx)));
    let web_action = web_url.map(|url| {
        let st = state.clone();
        quick_action_row("right-panel-open-web", "external-link", "Open in GitLab Web", "", false, window, cx, move |_, cx| {
            let msg = match safe_open_url(&url) { Ok(m) | Err(m) => m };
            st.update(cx, |s, cx| s.set_status(msg, cx));
        })
    });

    div()
        .id("studio-right-panel").w(px(STUDIO_RIGHT_PANEL_WIDTH)).h_full().flex_shrink_0()
        .rounded(px(STUDIO_PANEL_RADIUS)).border_1().border_color(border).bg(panel_bg)
        .shadow(ShadowLevel::Sm.box_shadows(dark)).overflow_hidden().flex().flex_col()
        .child(enter_fade_slide_x(
            "studio-right-panel-enter",
            div().relative().size_full().flex().flex_col()
                .child(
                    div().h(px(36.)).px_3().flex_shrink_0().border_b_1().border_color(t.border_subtle.hsla())
                        .flex().items_center().justify_between()
                        .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight()).text_color(t.text_heading.hsla()).child("Workspace"))
                        .child(GlCloseButton::new("studio-right-panel-close").on_click(move |_, w, cx| on_close(w, cx)).render_focusable(window, cx)),
                )
                .child(
                    div().id("studio-right-panel-body").flex_1().min_h_0().overflow_y_scroll()
                        .p_3().flex().flex_col().gap_3()
                        .child(project_card)
                        .child(
                            div().flex().flex_col().gap_1p5()
                                .child(div().text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Bold.weight()).text_color(t.text_subtle.hsla()).child("Activity"))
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
                                .child(div().text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Bold.weight()).text_color(t.text_subtle.hsla()).child("Quick actions"))
                                .child(act_palette)
                                .child(act_find)
                                .child(act_refresh)
                                .child(act_console)
                                .children(web_action),
                        ),
                )
                .child(
                    div().px_3().py_2().flex_shrink_0().border_t_1().border_color(t.border_subtle.hsla())
                        .flex().items_center().justify_between().gap_2().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla())
                        .child(div().truncate().child(format!("@{user}")))
                        .child(div().font_family(mono).truncate().child(host)),
                ),
            24.0,
            DurationToken::Medium,
            cx,
        ))
        .test_support()
}
