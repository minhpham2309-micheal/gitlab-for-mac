use gpui_kit::{
    component::WindowExt as _, Action, Context, Focusable as _, InteractiveElement as _,
    MouseButton, MouseDownEvent, NavigationDirection, Stateful, Window,
};

use super::actions::*;
use super::pajamas_theme::apply_theme_from_prefs;
use super::shell::AppShell;
use super::state::{AppState, ScreenCommand};

impl AppShell {
    pub(crate) fn toggle_right_panel(&mut self, cx: &mut Context<Self>) {
        self.right_panel_open = !self.right_panel_open;
        cx.notify();
    }

    pub(crate) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = !self.palette_open;
        if self.palette_open {
            let _ = self.find_file_modal.update(cx, |m, cx| m.close(cx));
            self.command_state.update(cx, |cmd, cx| cmd.set_query("", window, cx));
            self.command_state.focus_handle(cx).focus(window, cx);
        } else {
            self.focus_handle.focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn close_palette_only(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.palette_open { return false; }
        self.palette_open = false;
        if !self.is_find_file_open(cx) { self.focus_handle.focus(window, cx); }
        cx.notify();
        true
    }

    pub(crate) fn dismiss_top_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.close_palette_only(window, cx) { return true; }
        if self.state.update(cx, |s, cx| s.close_update_modal(cx)) { self.focus_handle.focus(window, cx); return true; }
        if self.find_file_modal.update(cx, |m, cx| m.close(cx)) { self.focus_handle.focus(window, cx); return true; }
        if self.state.read(cx).auth.adding_account {
            self.state.update(cx, |s, cx| s.cancel_add_account(cx));
            self.focus_handle.focus(window, cx);
            return true;
        }
        false
    }

    pub(crate) fn open_find_file(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.palette_open { self.palette_open = false; cx.notify(); }
        self.state.update(cx, |s, cx| s.dispatch_command(ScreenCommand::OpenFindFile, cx));
    }
}

/// Actions shared across both authenticated and login/add-account shells.
pub(crate) fn attach_common_actions(
    root: Stateful<gpui_kit::Div>,
    cx: &mut Context<AppShell>,
) -> Stateful<gpui_kit::Div> {
    root.on_action(cx.listener(|this, _: &ToggleTheme, _, cx| {
        let prefs = this.state().update(cx, |s, cx| s.toggle_theme(cx));
        apply_theme_from_prefs(&prefs, cx);
    }))
    .on_action(cx.listener(|this, _: &ZoomIn, _, cx| {
        let prefs = this.state().update(cx, |s, cx| s.step_ui_font_size(1, cx));
        apply_theme_from_prefs(&prefs, cx);
    }))
    .on_action(cx.listener(|this, _: &ZoomOut, _, cx| {
        let prefs = this.state().update(cx, |s, cx| s.step_ui_font_size(-1, cx));
        apply_theme_from_prefs(&prefs, cx);
    }))
    .on_action(cx.listener(|this, _: &ZoomReset, _, cx| {
        let prefs = this.state().update(cx, |s, cx| s.reset_ui_font_size(cx));
        apply_theme_from_prefs(&prefs, cx);
    }))
    .on_action(cx.listener(|this, _: &CheckForUpdates, _, cx| {
        this.state().update(cx, |s, cx| {
            s.open_update_modal(cx);
            s.check_for_updates(true, cx);
        });
    }))
    .on_action(cx.listener(|_, _: &OpenPajamasCatalog, _, cx| {
        let _ = super::screens::pajamas_catalog::open_pajamas_catalog_window(cx);
    }))
}

/// Actions available while unauthenticated (`LoginView` or `adding_account`).
/// Tab, navigation, palette, CI, and MR shortcuts are intentionally omitted.
pub(crate) fn attach_login_actions(
    root: Stateful<gpui_kit::Div>,
    cx: &mut Context<AppShell>,
) -> Stateful<gpui_kit::Div> {
    attach_common_actions(
        root.on_action(cx.listener(|this, _: &DismissOverlay, w, cx| {
            let _ = this.dismiss_top_overlay(w, cx);
        })),
        cx,
    )
}

fn on_tab_action<A: Action>(
    el: Stateful<gpui_kit::Div>,
    cx: &mut Context<AppShell>,
    f: impl Fn(&mut AppState, &mut Context<AppState>) + 'static,
) -> Stateful<gpui_kit::Div> {
    el.on_action(cx.listener(move |this, _: &A, w: &mut Window, cx| {
        if !this.state().read(cx).is_authenticated() {
            return;
        }
        let _ = this.dismiss_top_overlay(w, cx);
        w.close_all_dialogs(cx);
        this.state().update(cx, |s, cx| f(s, cx));
        this.focus_handle.focus(w, cx);
    }))
}

pub(crate) fn attach_tab_actions(
    mut root: Stateful<gpui_kit::Div>,
    cx: &mut Context<AppShell>,
) -> Stateful<gpui_kit::Div> {
    root = on_tab_action::<NewTab>(root, cx, |s, cx| { s.open_new_tab(cx); });
    root = on_tab_action::<CloseTab>(root, cx, |s, cx| {
        let id = s.active_tab_id;
        s.close_tab(id, cx);
    });
    root = on_tab_action::<ReopenClosedTab>(root, cx, |s, cx| { s.reopen_closed_tab(cx); });
    root = on_tab_action::<NextTab>(root, cx, |s, cx| s.cycle_tab(1, cx));
    root = on_tab_action::<PrevTab>(root, cx, |s, cx| s.cycle_tab(-1, cx));
    root = on_tab_action::<SelectTab1>(root, cx, |s, cx| s.select_tab_by_index(0, cx));
    root = on_tab_action::<SelectTab2>(root, cx, |s, cx| s.select_tab_by_index(1, cx));
    root = on_tab_action::<SelectTab3>(root, cx, |s, cx| s.select_tab_by_index(2, cx));
    root = on_tab_action::<SelectTab4>(root, cx, |s, cx| s.select_tab_by_index(3, cx));
    root = on_tab_action::<SelectTab5>(root, cx, |s, cx| s.select_tab_by_index(4, cx));
    root = on_tab_action::<SelectTab6>(root, cx, |s, cx| s.select_tab_by_index(5, cx));
    root = on_tab_action::<SelectTab7>(root, cx, |s, cx| s.select_tab_by_index(6, cx));
    root = on_tab_action::<SelectTab8>(root, cx, |s, cx| s.select_tab_by_index(7, cx));
    on_tab_action::<SelectLastTab>(root, cx, |s, cx| s.select_last_tab(cx))
}

pub(crate) fn navigate_history(
    shell: &mut AppShell,
    forward: bool,
    window: &mut Window,
    cx: &mut Context<AppShell>,
) {
    if window.has_active_dialog(cx) {
        return;
    }
    let can_nav = {
        let st = shell.state().read(cx);
        if !st.is_authenticated() || st.update.modal_open {
            return;
        }
        if forward { st.can_go_forward() } else { st.can_go_back() }
    };
    if !can_nav {
        return;
    }
    let _ = shell.dismiss_top_overlay(window, cx);
    shell.state().update(cx, |s, cx| {
        if forward { s.go_forward(cx); } else { s.go_back(cx); }
    });
}

/// Handles hardware mouse Back/Forward side buttons (and macOS swipe navigation
/// events that GPUI translates into `MouseButton::Navigate` mouse-down events).
pub(crate) fn attach_mouse_nav(
    root: Stateful<gpui_kit::Div>,
    cx: &mut Context<AppShell>,
) -> Stateful<gpui_kit::Div> {
    root.capture_any_mouse_down(cx.listener(|this, ev: &MouseDownEvent, w, cx| {
        let forward = match ev.button {
            MouseButton::Navigate(NavigationDirection::Back) => false,
            MouseButton::Navigate(NavigationDirection::Forward) => true,
            _ => return,
        };
        cx.stop_propagation();
        navigate_history(this, forward, w, cx);
    }))
}
