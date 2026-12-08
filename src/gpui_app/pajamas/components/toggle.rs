//! Pajamas `GlToggle` (42 contextual tokens, `200ms OutCubic` thumb slide) and
//! `GlColorModeToggle` bound to `ThemePreference::{Auto, Light, Dark}`.

use std::rc::Rc;

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    div, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _, PajamasTokens,
};
use crate::prefs::ThemePreference;

use super::segmented_control::{GlSegmentedControl, GlSegmentedOption};

/// Label placement relative to the toggle switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlToggleLabelPosition {
    #[default]
    Top,
    Left,
    Hidden,
}

type ToggleCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Pajamas accessible toggle switch with `200ms OutCubic` animated thumb.
#[derive(Clone)]
pub struct GlToggle {
    id: ElementId,
    label: SharedString,
    help: Option<SharedString>,
    checked: bool,
    disabled: bool,
    is_loading: bool,
    label_position: GlToggleLabelPosition,
    motion_ctx: MotionContext,
    on_change: Option<ToggleCb>,
}

impl GlToggle {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            help: None,
            checked,
            disabled: false,
            is_loading: false,
            label_position: GlToggleLabelPosition::Top,
            motion_ctx: MotionContext::system(),
            on_change: None,
        }
    }

    pub fn help(mut self, text: impl Into<SharedString>) -> Self { self.help = Some(text.into()); self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn is_loading(mut self, loading: bool) -> Self { self.is_loading = loading; self }
    pub fn label_position(mut self, pos: GlToggleLabelPosition) -> Self { self.label_position = pos; self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }
    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let (track_k, border_k, thumb_k, icon_k) = if self.checked {
            (
                token_keys::TOGGLE_SWITCH_TRACK_COLOR_CHECKED_DEFAULT,
                token_keys::TOGGLE_SWITCH_TRACK_BORDER_COLOR_CHECKED_DEFAULT,
                token_keys::TOGGLE_SWITCH_BACKGROUND_COLOR_CHECKED_DEFAULT,
                token_keys::TOGGLE_SWITCH_ICON_COLOR_CHECKED_DEFAULT,
            )
        } else {
            (
                token_keys::TOGGLE_SWITCH_TRACK_COLOR_UNCHECKED_DEFAULT,
                token_keys::TOGGLE_SWITCH_TRACK_BORDER_COLOR_UNCHECKED_DEFAULT,
                token_keys::TOGGLE_SWITCH_BACKGROUND_COLOR_UNCHECKED_DEFAULT,
                token_keys::TOGGLE_SWITCH_ICON_COLOR_UNCHECKED_DEFAULT,
            )
        };
        let track_bg = require_token_color(track_k, dark);
        let track_border = require_token_color(border_k, dark);
        let thumb_bg = require_token_color(thumb_k, dark);
        let icon_fg = require_token_color(icon_k, dark);
        let target = if self.checked { 1.0_f32 } else { 0.0_f32 };
        let slide = if self.motion_ctx.is_reduced(cx) {
            target
        } else {
            let policy = Transition::new(DurationToken::Medium.duration())
                .easing(PajamasEasing::OutCubic.to_gpui_easing())
                .reduced_motion(ReducedMotion::Finish);
            transition(self.id.clone(), target, policy, window, cx)
        };

        // 1px border shrinks the 44x24px track inner box to 42x22px, so 1px..=21px keeps symmetric 1px inner margins.
        let thumb_offset = 1.0 + slide * 20.0;
        let thumb_icon = if self.is_loading {
            let lid = ElementId::NamedChild(self.id.clone().into(), "spin".into());
            GlLoadingIcon::new(lid).size(GlLoadingSize::Sm).render(cx)
        } else {
            let name = if self.checked { "check-xs" } else { "close-xs" };
            GlIcon::new(name).size(GlIconSize::Px12).color(icon_fg).build(cx).into_any_element()
        };

        let next_val = !self.checked;
        let mut track = div()
            .id(self.id).relative().w(px(44.0)).h(px(24.0)).rounded(BorderRadius::Full.px())
            .bg(track_bg).border_1().border_color(track_border).flex_shrink_0()
            .child(
                div()
                    .absolute().top(px(1.0)).left(px(thumb_offset)).size(px(20.0))
                    .rounded(BorderRadius::Full.px()).bg(thumb_bg)
                    .flex().items_center().justify_center().child(thumb_icon),
            );

        if self.disabled || self.is_loading {
            track = track.opacity(0.5);
        } else {
            track = track.cursor_pointer();
            if let Some(cb) = self.on_change {
                track = track.on_click(move |_, w, cx| cb(next_val, w, cx));
            }
        }

        let label_el = (self.label_position != GlToggleLabelPosition::Hidden).then(|| {
            let mut col = div().flex().flex_col().child(
                div()
                    .text_size(TypeScale::S300.px())
                    .font_weight(FontWeightToken::Medium.weight())
                    .text_color(t.text_default.hsla())
                    .child(self.label),
            );
            if let Some(help) = self.help {
                col = col.child(
                    div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(help),
                );
            }
            col
        });

        let mut root = div().flex().gap(px(SpacingScale::S3));
        root = match self.label_position {
            GlToggleLabelPosition::Left => root.flex_row().items_center().children(label_el).child(track),
            GlToggleLabelPosition::Top => root.flex_col().children(label_el).child(track),
            GlToggleLabelPosition::Hidden => root.child(track),
        };
        root.into_any_element()
    }
}

type ThemeCb = Rc<dyn Fn(ThemePreference, &mut Window, &mut App)>;

/// Pajamas Light / Dark / Auto appearance switcher bound to [`ThemePreference`].
#[derive(Clone)]
pub struct GlColorModeToggle {
    id: ElementId,
    preference: ThemePreference,
    on_change: Option<ThemeCb>,
}

impl GlColorModeToggle {
    pub fn new(id: impl Into<ElementId>, preference: ThemePreference) -> Self {
        Self { id: id.into(), preference, on_change: None }
    }

    pub fn on_change(mut self, f: impl Fn(ThemePreference, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let options = vec![
            GlSegmentedOption::new("light", "Light").icon("sun"),
            GlSegmentedOption::new("dark", "Dark").icon("moon"),
            GlSegmentedOption::new("auto", "Auto").icon("appearance"),
        ];
        let mut ctrl = GlSegmentedControl::new(self.id, options, self.preference.as_str());
        if let Some(cb) = self.on_change {
            ctrl = ctrl.on_change(move |val, w, cx| {
                cb(ThemePreference::from_opt_str(Some(val)), w, cx);
            });
        }
        ctrl.render(cx)
    }
}
