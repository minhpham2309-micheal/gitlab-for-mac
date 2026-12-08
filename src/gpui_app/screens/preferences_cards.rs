//! Preferences Appearance, Motion, Spinner Style, Developer Catalog & Preview cards.

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        ActiveTheme as _, Selectable as _, Sizable as _,
    },
    div, px, rgb, Context, IntoElement, ParentElement as _, SharedString, Styled as _,
};

use crate::prefs::{MotionMode, Prefs, SpinnerStyle};

use super::super::pajamas::components::{
    GlAppearanceDropdown, GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize,
    GlSegmentedControl, GlSegmentedOption,
};
use super::super::pajamas_theme::status_color;
use super::pajamas_catalog::open_pajamas_catalog_window;
use super::preferences::PreferencesView;

const RADIUS_PRESETS: &[(u16, &str)] = &[(0, "Square"), (4, "Compact"), (8, "Default"), (12, "Rounded")];

pub fn render_appearance_card(
    prefs: &Prefs,
    window: &mut gpui_kit::Window,
    cx: &mut Context<PreferencesView>,
) -> impl IntoElement + use<> {
    let theme_pref = prefs.theme_preference();
    let radius = prefs.radius();
    let sw = prefs.sidebar_width();
    let collapsed = prefs.sidebar_collapsed;

    let v_theme = cx.entity().clone();
    let color_mode = GlAppearanceDropdown::new("pref-theme-mode", theme_pref)
        .on_change(move |next, w, cx| {
            v_theme.update(cx, |v, cx| v.apply_in_window(|p| p.theme_mode = Some(next.as_str().into()), w, cx));
        })
        .render(window, cx);
    let mono_font = cx.theme().mono_font_family.clone();
    let fg_color = cx.theme().foreground;

    card_shell("Appearance & Layout", cx)
        .child(setting_row("Theme", "GitLab Pajamas Light / Dark / macOS Auto (⌘⇧D)", color_mode, cx))
        .child(setting_row(
            "Corner radius",
            "Roundness of cards, inputs, and buttons",
            div().flex().flex_wrap().gap_1().children(RADIUS_PRESETS.iter().map(|&(r, label)| {
                Button::new(SharedString::from(format!("pref-rad-{r}")))
                    .outline().xsmall().selected(radius == r).label(format!("{label} ({r}px)"))
                    .on_click(cx.listener(move |v, _, _, cx| v.apply(|p| p.radius = Some(r), cx)))
            })),
            cx,
        ))
        .child(setting_row(
            "Sidebar width",
            "Expanded Super Sidebar width (200–340px)",
            div().flex().items_center().gap_1p5()
                .child(Button::new("pref-sw-dec").outline().xsmall().label("−").on_click(cx.listener(move |v, _, _, cx| v.apply(|p| p.sidebar_width = Some(sw.saturating_sub(16).max(200)), cx))))
                .child(div().w(px(56.)).text_center().text_xs().font_family(mono_font).text_color(fg_color).child(format!("{sw}px")))
                .child(Button::new("pref-sw-inc").outline().xsmall().label("+").on_click(cx.listener(move |v, _, _, cx| v.apply(|p| p.sidebar_width = Some((sw + 16).min(340)), cx))))
                .child(Button::new("pref-sw-col").ghost().xsmall().selected(collapsed).label(if collapsed { "Collapsed" } else { "Expanded" }).on_click(cx.listener(move |v, _, _, cx| v.apply(|p| p.sidebar_collapsed = !collapsed, cx)))),
            cx,
        ))
}

pub fn render_motion_and_developer_card(prefs: &Prefs, cx: &mut Context<PreferencesView>) -> impl IntoElement + use<> {
    let (v_spin, v_mot) = (cx.entity().clone(), cx.entity().clone());
    let spinner_ctrl = GlSegmentedControl::new(
        "pref-spinner-style",
        vec![GlSegmentedOption::new("arc", "ArcSpinner"), GlSegmentedOption::new("pajamas", "Pajamas")],
        prefs.spinner_style().as_str(),
    )
    .on_change(move |val, w, cx| {
        let next = SpinnerStyle::from_opt_str(Some(val));
        v_spin.update(cx, |v, cx| v.apply_in_window(|p| p.spinner_style = Some(next.as_str().into()), w, cx));
    })
    .render(cx);

    let motion_ctrl = GlSegmentedControl::new(
        "pref-motion-mode",
        vec![
            GlSegmentedOption::new("system", "Follow macOS"),
            GlSegmentedOption::new("reduce", "Reduce Motion"),
            GlSegmentedOption::new("always", "Always Animate"),
        ],
        prefs.motion_mode().as_str(),
    )
    .on_change(move |val, w, cx| {
        let next = MotionMode::from_opt_str(Some(val));
        v_mot.update(cx, |v, cx| v.apply_in_window(|p| p.motion_mode = Some(next.as_str().into()), w, cx));
    })
    .render(cx);

    let catalog_btn = GlButton::new("pref-open-pajamas-catalog")
        .label("Open Pajamas Catalog").icon("tanuki")
        .category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
        .on_click(|_, _, cx| { let _ = open_pajamas_catalog_window(cx); })
        .render(cx);

    card_shell("Pajamas Motion & Developer", cx)
        .child(setting_row("Loading spinner", "Choose Pajamas GlLoadingIcon (default) or ArcSpinner", spinner_ctrl, cx))
        .child(setting_row("Motion & Reduce Motion", "Follow macOS Accessibility Reduce Motion or override", motion_ctrl, cx))
        .child(setting_row("Pajamas Design System Catalog", "Inspect all offline tokens, icons, charts, and animations", catalog_btn, cx))
}

pub fn render_viewer_and_preview_cards(prefs: &Prefs, cx: &mut Context<PreferencesView>) -> impl IntoElement {
    let theme = cx.theme();
    let split = prefs.default_diff_split;
    let wrap = prefs.default_log_wrap;

    div().flex().flex_col().gap_4()
        .child(
            card_shell("Editor & Viewer Defaults", cx)
                .child(setting_row(
                    "Default MR diff layout",
                    "Initial display mode on Merge Request Changes",
                    div().flex().gap_1p5()
                        .child(Button::new("pref-diff-uni").outline().small().selected(!split).label("Unified").on_click(cx.listener(|v, _, _, cx| v.apply(|p| p.default_diff_split = false, cx))))
                        .child(Button::new("pref-diff-spl").outline().small().selected(split).label("Side-by-side").on_click(cx.listener(|v, _, _, cx| v.apply(|p| p.default_diff_split = true, cx)))),
                    cx,
                ))
                .child(setting_row(
                    "Job log long lines",
                    "Default overflow behavior in virtualized CI logs",
                    div().flex().gap_1p5()
                        .child(Button::new("pref-log-hscroll").outline().small().selected(!wrap).label("Horizontal scroll").on_click(cx.listener(|v, _, _, cx| v.apply(|p| p.default_log_wrap = false, cx))))
                        .child(Button::new("pref-log-compact").outline().small().selected(wrap).label("Compact truncate").on_click(cx.listener(|v, _, _, cx| v.apply(|p| p.default_log_wrap = true, cx)))),
                    cx,
                )),
        )
        .child(
            card_shell("Live Preview", cx)
                .child(
                    div().flex().items_center().justify_between().gap_2()
                        .child(div().text_sm().text_color(theme.foreground).child("!142 feat: upgrade GPUI native GitLab client"))
                        .child(GlBadge::new("pref-prev-pass").label("passed").variant(GlBadgeVariant::Success).render(cx)),
                )
                .child(div().text_xs().text_color(theme.muted_foreground).child(format!("UI: {} {}px · Code: {} {}px", prefs.ui_font_family(), prefs.ui_font_size(), prefs.mono_font_family(), prefs.mono_font_size())))
                .child(
                    div().p_2().rounded_md().bg(rgb(0x121117)).font_family(theme.mono_font_family.clone())
                        .text_size(theme.mono_font_size).text_color(status_color("success", true))
                        .child("$ cargo test --locked  # all suites passed"),
                ),
        )
}

pub(crate) fn card_shell(title: &'static str, cx: &Context<PreferencesView>) -> gpui_kit::Div {
    let theme = cx.theme();
    div().w_full().min_w_0().p_4().rounded_lg().border_1().border_color(theme.border)
        .bg(theme.list_head).flex().flex_col().gap_3()
        .child(div().text_sm().text_color(theme.foreground).child(title))
}

pub(crate) fn setting_row(
    label: &'static str,
    hint: &'static str,
    control: impl IntoElement,
    cx: &Context<PreferencesView>,
) -> impl IntoElement {
    let theme = cx.theme();
    div().w_full().min_w_0().pt_2().border_t_1().border_color(theme.border.opacity(0.45))
        .flex().items_start().justify_between().gap_4()
        .child(
            div().flex_1().min_w_0().flex().flex_col().gap_0p5()
                .child(div().text_sm().text_color(theme.foreground).child(label))
                .child(div().text_xs().text_color(theme.muted_foreground).child(hint)),
        )
        .child(div().flex_shrink_0().child(control))
}
