use gpui_kit::{
    div, px, AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::updater::manifest::format_bytes;
use crate::updater::{UpdateInfo, CURRENT_VERSION};

use super::markdown::{safe_markdown, MarkdownProjectContext};
use super::pajamas::{
    components::{GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize},
    foundations::{BorderRadius, FontWeightToken, GlIcon, GlIconSize, ShadowLevel, TypeScale},
    motion::{presets::{enter_fade, enter_fade_slide_y}, DurationToken},
    tokens::ActivePajamasTokens as _,
};
use super::state::AppState;
use super::update_modal_body::render_phase_body_and_footer;

pub fn render_update_modal(
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let st = state.read(cx);
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    let phase = st.update.phase.clone();
    let target = st.update.install_target.clone();
    let can_dismiss = st.update.can_dismiss_modal();
    let channel_label = st.prefs.update_channel.label();

    let close_bg = state.clone();
    let close_btn_st = state.clone();
    let header = div()
        .px_5()
        .py_4()
        .border_b_1()
        .border_color(t.border_subtle.hsla())
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(GlIcon::new("rocket").size(GlIconSize::Px16).color(t.icon_success.hsla()).build(cx))
                .child(
                    div()
                        .text_size(TypeScale::S400.px())
                        .font_weight(FontWeightToken::Bold.weight())
                        .text_color(t.text_heading.hsla())
                        .child("GitLab for Mac Update"),
                )
                .child(GlBadge::new("update-channel-badge").label(channel_label).variant(GlBadgeVariant::Neutral).render(cx)),
        )
        .child(
            GlButton::new("update-modal-close")
                .category(GlButtonCategory::Tertiary)
                .size(GlButtonSize::Small)
                .icon("close")
                .disabled(!can_dismiss)
                .tooltip("Close")
                .aria_label("Close")
                .on_click(move |_, _, cx| {
                    close_btn_st.update(cx, |s, cx| {
                        s.close_update_modal(cx);
                    });
                })
                .render_focusable(window, cx),
        );

    let (body, footer) = render_phase_body_and_footer(&phase, &target, state, window, cx);

    let card = enter_fade_slide_y(
        "update-modal-enter",
        div()
            .id("update-modal-card")
            .role(Role::Dialog)
            .aria_label("GitLab for Mac Update")
            .relative()
            .w(px(620.))
            .rounded(BorderRadius::Xl2.px())
            .border_0()
            .shadow(ShadowLevel::Lg.box_shadows(dark))
            .bg(t.bg_overlap.hsla())
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(header)
            .child(div().p_5().flex().flex_col().gap_3().child(body))
            .child(
                div()
                    .px_5()
                    .py_3()
                    .border_t_1()
                    .border_color(t.border_subtle.hsla())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(footer),
            )
            .test_support(),
        -12.0,
        DurationToken::Medium,
        cx,
    );

    enter_fade(
        "update-modal-bg-enter",
        div()
            .id("update-modal-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(64.))
            .bg(t.bg_overlay.hsla())
            .on_click(move |_, _, cx| {
                if can_dismiss {
                    close_bg.update(cx, |s, cx| s.close_update_modal(cx));
                }
            })
            .child(card)
            .test_support(),
        DurationToken::Fast,
        cx,
    )
}

pub(super) fn render_release_summary(info: &UpdateInfo, cx: &App) -> AnyElement {
    let t = cx.pajamas();
    let size_text = if info.asset_size > 0 {
        format!(" · {}", format_bytes(info.asset_size))
    } else {
        String::new()
    };
    let date_text = info
        .published_at
        .as_deref()
        .and_then(|s| s.get(..10))
        .map(|d| format!(" · {d}"))
        .unwrap_or_default();
    let notes_md = if info.notes.is_empty() {
        "_No release notes provided for this version._".to_string()
    } else {
        info.notes.clone()
    };
    let md_id = SharedString::from(format!("update-release-notes-md-{}", info.version));

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(TypeScale::S300.px())
                        .font_weight(FontWeightToken::Bold.weight())
                        .text_color(t.text_default.hsla())
                        .child(info.name.clone()),
                )
                .child(
                    GlBadge::new("update-version-badge")
                        .label(format!("v{CURRENT_VERSION} → v{}", info.version))
                        .variant(GlBadgeVariant::Success)
                        .render(cx),
                ),
        )
        .child(
            div()
                .text_size(TypeScale::S100.px())
                .text_color(t.text_subtle.hsla())
                .child(format!("{}{size_text}{date_text}", info.asset_name)),
        )
        .child(
            div()
                .id("update-release-notes")
                .w_full()
                .max_h(px(340.))
                .overflow_y_scroll()
                .px_4()
                .py_3()
                .rounded(BorderRadius::Lg.px())
                .bg(t.bg_subtle.hsla())
                .border_1()
                .border_color(t.border_subtle.hsla())
                .text_size(TypeScale::S300.px())
                .text_color(t.text_default.hsla())
                .child(safe_markdown(md_id, notes_md, MarkdownProjectContext::default()))
                .test_support(),
        )
        .into_any_element()
}
