use gpui_kit::{
    div, AnyElement, App, Entity, IntoElement, ParentElement as _, Styled as _, Window,
};

use crate::updater::manifest::format_bytes;
use crate::updater::{current_macos_arch, InstallTarget, UpdateInfo, CURRENT_VERSION};

use super::pajamas::{
    components::{
        GlAlert, GlAlertVariant, GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant,
    },
    foundations::TypeScale,
    loading::{render_app_spinner, GlLoadingSize, GlProgressBar, GlProgressVariant},
    tokens::ActivePajamasTokens as _,
};
use super::safe_url::safe_open_url;
use super::state::{AppState, UpdatePhase};
use super::update_modal::render_release_summary;

pub(super) fn render_phase_body_and_footer(
    phase: &UpdatePhase,
    target: &InstallTarget,
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, AnyElement) {
    let spinner_style = state.read(cx).prefs.spinner_style();
    let t = cx.pajamas();
    match phase {
        UpdatePhase::Checking => (
            div()
                .py_4().flex().items_center().gap_2()
                .child(render_app_spinner("update-checking-spin", GlLoadingSize::Sm, spinner_style, cx))
                .child(div().text_size(TypeScale::S300.px()).text_color(t.text_default.hsla()).child("Checking GitHub Releases…"))
                .into_any_element(),
            close_footer(state, false, window, cx),
        ),
        UpdatePhase::Idle => render_up_to_date(None, state, window, cx),
        UpdatePhase::UpToDate { note, .. } => render_up_to_date(note.as_deref(), state, window, cx),
        UpdatePhase::Available(info) => render_available(info, target, state, window, cx),
        UpdatePhase::Downloading { info, downloaded, total } => {
            render_downloading(info, *downloaded, *total, state, window, cx)
        }
        UpdatePhase::Verifying { info } | UpdatePhase::Installing { info } => {
            let is_installing = matches!(phase, UpdatePhase::Installing { .. });
            let msg = if is_installing {
                "Replacing app bundle and restarting GitLab for Mac…"
            } else {
                "Verifying SHA-256 checksum and macOS code signature…"
            };
            let body = div()
                .flex().flex_col().gap_2p5()
                .child(render_release_summary(info, cx))
                .child(
                    div().flex().items_center().gap_2()
                        .child(render_app_spinner("update-phase-spin", GlLoadingSize::Sm, spinner_style, cx))
                        .child(div().text_size(TypeScale::S100.px()).text_color(t.text_default.hsla()).child(msg)),
                )
                .into_any_element();
            (body, close_footer(state, is_installing, window, cx))
        }
        UpdatePhase::Error { message, info } => render_error(message, info.as_deref(), state, window, cx),
    }
}

fn render_up_to_date(
    note: Option<&str>,
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, AnyElement) {
    let t = cx.pajamas();
    let (st_check, st_close) = (state.clone(), state.clone());
    let detail = note.map(str::to_string).unwrap_or_else(|| {
        format!(
            "GitLab for Mac v{CURRENT_VERSION} ({}) is the latest release on this channel.",
            current_macos_arch()
        )
    });
    let body = div()
        .flex().flex_col().gap_1p5()
        .child(div().text_size(TypeScale::S300.px()).text_color(t.text_success.hsla()).child("You’re up to date"))
        .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(detail))
        .into_any_element();
    let recheck = GlButton::new("update-recheck-btn").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
        .label("Check again").on_click(move |_, _, cx| st_check.update(cx, |s, cx| s.check_for_updates(true, cx)))
        .render_focusable(window, cx);
    let done = GlButton::new("update-done-btn").variant(GlButtonVariant::Confirm).size(GlButtonSize::Small)
        .label("Close").on_click(move |_, _, cx| st_close.update(cx, |s, cx| { s.close_update_modal(cx); }))
        .render_focusable(window, cx);
    let footer = div().w_full().flex().items_center().justify_end().gap_2().child(recheck).child(done).into_any_element();
    (body, footer)
}

fn render_available(
    info: &UpdateInfo,
    target: &InstallTarget,
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, AnyElement) {
    let note_box = target.info_note().map(|note| {
        GlAlert::new("update-target-note", note).variant(GlAlertVariant::Info).dismissible(false).render(window, cx)
    });
    let body = div().flex().flex_col().gap_2p5().child(render_release_summary(info, cx)).children(note_box).into_any_element();

    let open_url = info.dmg_download_url.clone().unwrap_or_else(|| info.html_url.clone());
    let release_url = info.html_url.clone();
    let (st_skip, st_later, st_install) = (state.clone(), state.clone(), state.clone());
    let primary_btn = if target.can_install_in_app() {
        GlButton::new("update-install-btn").variant(GlButtonVariant::Confirm).size(GlButtonSize::Small)
            .label(target.action_label()).on_click(move |_, _, cx| st_install.update(cx, |s, cx| s.start_update_install(cx)))
            .render_focusable(window, cx)
    } else {
        GlButton::new("update-open-release-btn").variant(GlButtonVariant::Confirm).size(GlButtonSize::Small)
            .icon("external-link").label(target.action_label()).on_click(move |_, _, _| { let _ = safe_open_url(&open_url); })
            .render_focusable(window, cx)
    };
    let gh_btn = GlButton::new("update-github-link").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
        .icon("external-link").label("View on GitHub").on_click(move |_, _, _| { let _ = safe_open_url(&release_url); })
        .render_focusable(window, cx);
    let skip_btn = GlButton::new("update-skip-btn").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
        .label("Skip version").on_click(move |_, _, cx| st_skip.update(cx, |s, cx| s.dismiss_available_update(cx)))
        .render_focusable(window, cx);
    let later_btn = GlButton::new("update-later-btn").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
        .label("Later").on_click(move |_, _, cx| st_later.update(cx, |s, cx| { s.close_update_modal(cx); }))
        .render_focusable(window, cx);
    let footer = div()
        .w_full().flex().items_center().justify_between().gap_2()
        .child(gh_btn)
        .child(div().flex().items_center().gap_1p5().child(skip_btn).child(later_btn).child(primary_btn))
        .into_any_element();
    (body, footer)
}

fn render_downloading(
    info: &UpdateInfo,
    downloaded: u64,
    total: Option<u64>,
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, AnyElement) {
    let pct = total
        .filter(|&t| t > 0)
        .map(|t| ((downloaded as f32 / t as f32) * 100.0).clamp(0.0, 100.0))
        .unwrap_or(15.0);
    let pct_label = total
        .filter(|&t| t > 0)
        .map(|t| format!("{} / {} ({}%)", format_bytes(downloaded), format_bytes(t), ((downloaded.saturating_mul(100)) / t).min(100)))
        .unwrap_or_else(|| format!("Downloaded {}", format_bytes(downloaded)));
    let progress = GlProgressBar::new("update-download-progress", pct)
        .max(100.0).variant(GlProgressVariant::Info).height(8.0).aria_label("Download progress")
        .render(window, cx);
    let body = div()
        .flex().flex_col().gap_2p5()
        .child(render_release_summary(info, cx))
        .child(
            div().flex().flex_col().gap_1p5()
                .child(div().text_size(TypeScale::S100.px()).text_color(cx.pajamas().text_default.hsla()).child(format!("Downloading… {pct_label}")))
                .child(progress),
        )
        .into_any_element();
    let st_cancel = state.clone();
    let cancel_btn = GlButton::new("update-cancel-dl").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
        .label("Cancel").on_click(move |_, _, cx| st_cancel.update(cx, |s, cx| s.cancel_update_download(cx)))
        .render_focusable(window, cx);
    let footer = div().w_full().flex().justify_end().child(cancel_btn).into_any_element();
    (body, footer)
}

fn render_error(
    message: &str,
    info: Option<&UpdateInfo>,
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, AnyElement) {
    let body = GlAlert::new("update-error-alert", message.to_string())
        .variant(GlAlertVariant::Danger).dismissible(false).render(window, cx);
    let (st_retry, st_close) = (state.clone(), state.clone());
    let release_url = info.map(|i| i.html_url.clone());
    let open_btn = release_url.map(|url| {
        GlButton::new("update-err-open").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
            .icon("external-link").label("Open Releases").on_click(move |_, _, _| { let _ = safe_open_url(&url); })
            .render_focusable(window, cx)
    });
    let retry_btn = GlButton::new("update-err-retry").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
        .label("Retry").on_click(move |_, _, cx| st_retry.update(cx, |s, cx| s.check_for_updates(true, cx)))
        .render_focusable(window, cx);
    let close_btn = GlButton::new("update-err-close").variant(GlButtonVariant::Confirm).size(GlButtonSize::Small)
        .label("Close").on_click(move |_, _, cx| st_close.update(cx, |s, cx| { s.close_update_modal(cx); }))
        .render_focusable(window, cx);
    let footer = div()
        .w_full().flex().items_center().justify_end().gap_2()
        .children(open_btn).child(retry_btn).child(close_btn).into_any_element();
    (body, footer)
}

fn close_footer(state: &Entity<AppState>, disabled: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let st_close = state.clone();
    let btn = GlButton::new("update-modal-close-footer").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
        .disabled(disabled).label("Close").on_click(move |_, _, cx| st_close.update(cx, |s, cx| { s.close_update_modal(cx); }))
        .render_focusable(window, cx);
    div().w_full().flex().justify_end().child(btn).into_any_element()
}
