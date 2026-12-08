//! Pajamas 2-state `GlColorModeToggle` (sun/moon icon button) and 3-mode `GlAppearanceDropdown`.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::dropdowns::{GlBaseDropdown, GlDropdownColors, GlDropdownWidth};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;
use crate::prefs::ThemePreference;

use super::button::{GlButton, GlButtonCategory, GlButtonSize};
use super::{child_id, keyed_focus_handle};

type BoolCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type ThemeCb = Rc<dyn Fn(ThemePreference, &mut Window, &mut App)>;

/// Pajamas 2-state light/dark sun/moon icon toggle button (`GlColorModeToggle`).
#[derive(Clone)]
pub struct GlColorModeToggle {
    id: ElementId,
    is_dark: bool,
    size: GlButtonSize,
    focus_handle: Option<FocusHandle>,
    on_toggle: Option<BoolCb>,
}

impl GlColorModeToggle {
    pub fn new(id: impl Into<ElementId>, is_dark: bool) -> Self {
        Self { id: id.into(), is_dark, size: GlButtonSize::Medium, focus_handle: None, on_toggle: None }
    }

    pub fn size(mut self, size: GlButtonSize) -> Self { self.size = size; self }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    pub fn render_focusable(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let fh = keyed_focus_handle(&self.id, "fh", self.focus_handle.take(), window, cx);
        self.focus_handle(fh).render(cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let (icon, tip) = if self.is_dark {
            ("sun", "Switch to light mode")
        } else {
            ("moon", "Switch to dark mode")
        };
        let next = !self.is_dark;
        let mut btn = GlButton::new(self.id)
            .icon(icon)
            .category(GlButtonCategory::Tertiary)
            .size(self.size)
            .tooltip(tip)
            .aria_label(tip);
        if let Some(fh) = self.focus_handle {
            btn = btn.focus_handle(fh);
        }
        if let Some(cb) = self.on_toggle {
            btn = btn.on_click(move |_, w, cx| cb(next, w, cx));
        }
        btn.render(cx)
    }
}

/// Pajamas 3-mode (`Light` / `Dark` / `Auto`) appearance dropdown bound to [`ThemePreference`].
#[derive(Clone)]
pub struct GlAppearanceDropdown {
    id: ElementId,
    preference: ThemePreference,
    on_change: Option<ThemeCb>,
}

impl GlAppearanceDropdown {
    pub fn new(id: impl Into<ElementId>, preference: ThemePreference) -> Self {
        Self { id: id.into(), preference, on_change: None }
    }

    pub fn on_change(mut self, f: impl Fn(ThemePreference, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn label_for(pref: ThemePreference) -> &'static str {
        match pref {
            ThemePreference::Light => "Light",
            ThemePreference::Dark => "Dark",
            ThemePreference::Auto => "Auto (macOS)",
        }
    }

    pub fn icon_for(pref: ThemePreference) -> &'static str {
        match pref {
            ThemePreference::Light => "sun",
            ThemePreference::Dark => "moon",
            ThemePreference::Auto => "appearance",
        }
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let open_state = window.use_keyed_state(child_id(&self.id, "open"), cx, |_, _| false);
        let is_open = *open_state.read(cx);
        let open_toggle = open_state.clone();
        let current = self.preference;
        let on_change = self.on_change;
        let root_id = self.id.clone();

        GlBaseDropdown::new(self.id, is_open, Self::label_for(current))
            .width(GlDropdownWidth::Sm)
            .on_open_change(move |next, _, cx| {
                open_toggle.update(cx, |slot, cx| { *slot = next; cx.notify(); });
            })
            .panel(move |_, cx| {
                let dark = cx.pajamas_is_dark();
                let t = cx.pajamas();
                let colors = GlDropdownColors::resolve(dark);
                let mut list = div().p(px(SpacingScale::S2)).flex().flex_col().gap(px(2.0));
                for mode in [ThemePreference::Light, ThemePreference::Dark, ThemePreference::Auto] {
                    let selected = mode == current;
                    let cb = on_change.clone();
                    let st_close = open_state.clone();
                    let row = div()
                        .id(child_id(&root_id, mode.as_str()))
                        .px(px(SpacingScale::S3))
                        .py(px(SpacingScale::S2))
                        .rounded(BorderRadius::Md.px())
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(SpacingScale::S2))
                        .text_size(TypeScale::S300.px())
                        .text_color(colors.item_text)
                        .hover(move |s| s.bg(colors.item_hover_bg))
                        .on_click(move |_, w, cx| {
                            st_close.update(cx, |slot, cx| { *slot = false; cx.notify(); });
                            if let Some(cb) = &cb { cb(mode, w, cx); }
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(SpacingScale::S2))
                                .child(GlIcon::new(Self::icon_for(mode)).size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
                                .child(
                                    div()
                                        .font_weight(if selected { FontWeightToken::Bold.weight() } else { FontWeightToken::Normal.weight() })
                                        .child(Self::label_for(mode)),
                                ),
                        )
                        .children(selected.then(|| {
                            GlIcon::new("check").size(GlIconSize::Px16).color(t.icon_default.hsla()).build(cx)
                        }));
                    list = list.child(row);
                }
                list.into_any_element()
            })
            .render(window, cx)
    }
}
