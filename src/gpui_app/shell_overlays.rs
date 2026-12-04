//! Shell chrome overlay builders extracted from `shell.rs` to keep every module ≤ 200 lines.

use gpui_kit::{
    component::command::CommandState, div, px, AnyElement, App, Context, Entity,
    InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::prefs::SpinnerStyle;

use super::{
    arc_spinner::ArcSpinner,
    pajamas::{
        loading::{GlLoadingIcon, GlLoadingSize},
        tokens::ActivePajamasTokens as _,
    },
    palette::render_palette_overlay,
    shell::AppShell,
    state::AppState,
    studio_right_panel::render_studio_right_panel,
    studio_right_rail::render_studio_right_rail,
    update_modal::render_update_modal,
};

/// Build the busy indicator honoring the user's configured [`SpinnerStyle`].
pub(crate) fn render_configured_spinner(
    id: &'static str,
    style: SpinnerStyle,
    cx: &App,
) -> AnyElement {
    match style {
        SpinnerStyle::Arc => ArcSpinner::new().small().into_any_element(),
        SpinnerStyle::Pajamas => GlLoadingIcon::new(id).size(GlLoadingSize::Sm).render(cx),
    }
}

/// Placeholder shown while a restored repository tab hydrates.
pub(crate) fn render_tab_restoring_placeholder(state: &Entity<AppState>, cx: &App) -> AnyElement {
    let style = state.read(cx).prefs.spinner_style();
    let t = cx.pajamas();
    div()
        .id("tab-restoring-placeholder")
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .text_xs()
        .text_color(t.text_subtle.hsla())
        .child(render_configured_spinner("tab-restore-spin", style, cx))
        .child("Restoring repository…")
        .test_support()
        .into_any_element()
}

/// Build the Studio right rail, optional Studio right panel, update modal, and command palette.
pub(crate) struct ShellOverlayLayers {
    pub right_rail: AnyElement,
    pub right_panel: Option<AnyElement>,
    pub palette: Option<AnyElement>,
    pub update_modal: Option<AnyElement>,
}

pub(crate) fn build_shell_overlays(
    state: &Entity<AppState>,
    command_state: &Entity<CommandState>,
    right_panel_open: bool,
    palette_open: bool,
    window: &mut Window,
    cx: &mut Context<AppShell>,
) -> ShellOverlayLayers {
    let weak_rail = cx.entity().downgrade();
    let right_rail = render_studio_right_rail(
        state,
        right_panel_open,
        move |_, cx| {
            let _ = weak_rail.update(cx, |this, cx| this.toggle_right_panel(cx));
        },
        window,
        cx,
    )
    .into_any_element();

    let right_panel = right_panel_open.then(|| {
        let weak = cx.entity().downgrade();
        render_studio_right_panel(
            state,
            move |_, cx| {
                let _ = weak.update(cx, |this, cx| this.toggle_right_panel(cx));
            },
            cx,
        )
        .into_any_element()
    });

    let palette = palette_open.then(|| {
        let weak = cx.entity().downgrade();
        render_palette_overlay(
            command_state,
            state,
            move |w, cx| {
                let _ = weak.update(cx, |this, cx| this.close_palette_only(w, cx));
            },
            cx,
        )
        .into_any_element()
    });

    let update_modal = state.read(cx).update.modal_open.then(|| {
        render_update_modal(state, cx).into_any_element()
    });

    ShellOverlayLayers { right_rail, right_panel, palette, update_modal }
}
