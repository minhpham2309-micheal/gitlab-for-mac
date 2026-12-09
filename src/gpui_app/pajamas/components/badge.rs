//! Pajamas `GlBadge` (6 semantic variants, `px:6 py:2`, weight `400`, `16px` icon, hover border & focus ring).

use std::rc::Rc;

use gpui_kit::{
    div, px, transparent_black, AnyElement, App, ClickEvent, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement as _, KeyDownEvent, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{require_token_color, ActivePajamasTokens as _};

use super::{keyed_focus_handle, tooltip::GlTooltip};

/// Official Pajamas badge semantic variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlBadgeVariant {
    #[default]
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
    Tier,
}

#[derive(Debug, Clone, Copy)]
pub struct BadgeColors {
    pub bg: Hsla,
    pub bg_hover: Hsla,
    pub bg_active: Hsla,
    pub border_hover: Hsla,
    pub fg: Hsla,
    pub fg_hover: Hsla,
    pub icon: Hsla,
    pub icon_hover: Hsla,
}

impl GlBadgeVariant {
    pub fn colors(self, dark: bool) -> BadgeColors {
        let slug = match self {
            Self::Neutral => "neutral",
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Danger => "danger",
            Self::Tier => "tier",
        };
        let tk = |key: &str| require_token_color(key, dark);
        BadgeColors {
            bg: tk(&format!("badge.{slug}.background.color.default")),
            bg_hover: tk(&format!("badge.{slug}.background.color.hover")),
            bg_active: tk(&format!("badge.{slug}.background.color.active")),
            border_hover: tk(&format!("badge.{slug}.border.color.hover")),
            fg: tk(&format!("badge.{slug}.text.color.default")),
            fg_hover: tk(&format!("badge.{slug}.text.color.hover")),
            icon: tk(&format!("badge.{slug}.icon.color.default")),
            icon_hover: tk(&format!("badge.{slug}.icon.color.hover")),
        }
    }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas status/count pill badge supporting icon-only, truncation tooltip, and interactive focus ring.
#[derive(Clone)]
pub struct GlBadge {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<SharedString>,
    variant: GlBadgeVariant,
    max_width_px: Option<f32>,
    tooltip: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    on_click: Option<ClickCb>,
}

impl GlBadge {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: None,
            variant: GlBadgeVariant::Neutral,
            max_width_px: None,
            tooltip: None,
            focus_handle: None,
            on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self { self.label = Some(label.into()); self }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn variant(mut self, variant: GlBadgeVariant) -> Self { self.variant = variant; self }
    pub fn max_width(mut self, px_val: f32) -> Self { self.max_width_px = Some(px_val); self }
    pub fn tooltip(mut self, tip: impl Into<SharedString>) -> Self { self.tooltip = Some(tip.into()); self }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn render_focusable(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let fh = keyed_focus_handle(&self.id, "fh", self.focus_handle.take(), window, cx);
        self.focus_handle(fh).render(cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let colors = self.variant.colors(dark);
        let icon_only = self.label.is_none() && self.icon.is_some();
        let interactive = self.on_click.is_some();
        let grp: SharedString = format!("gl-badge-{}", self.id).into();
        let mut el = div()
            .id(self.id)
            .group(grp.clone())
            .h(px(20.0))
            .px(px(if icon_only { 4.0 } else { SpacingScale::S2_5 }))
            .py(px(2.0))
            .rounded(BorderRadius::Full.px())
            .border_1()
            .border_color(transparent_black())
            .bg(colors.bg)
            .text_color(colors.fg)
            .text_size(TypeScale::S100.px())
            .font_weight(FontWeightToken::Normal.weight())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(SpacingScale::S2));

        if let Some(mw) = self.max_width_px {
            el = el.max_w(px(mw));
        }
        let tip = self.tooltip.or_else(|| self.max_width_px.and_then(|_| self.label.clone()));
        if let Some(tip_text) = tip {
            el = el.tooltip(move |w, cx| GlTooltip::new(tip_text.clone()).build(w, cx));
        }
        if let Some(fh) = &self.focus_handle {
            el = el.track_focus(fh).focus(move |s| s.shadow(FocusRing::shadows(dark)));
        }
        if let Some(icon_name) = self.icon {
            let mut icon_svg = GlIcon::new(icon_name).size(GlIconSize::Px16).color(colors.icon).build(cx);
            if interactive {
                icon_svg = icon_svg.group_hover(grp, move |s| s.text_color(colors.icon_hover));
            }
            el = el.child(icon_svg);
        }
        if let Some(label) = self.label {
            let mut lbl = div().child(label);
            if self.max_width_px.is_some() { lbl = lbl.min_w_0().truncate(); }
            el = el.child(lbl);
        }
        if let Some(cb) = self.on_click {
            let key_cb = cb.clone();
            el = el
                .role(Role::Button)
                .cursor_pointer()
                .on_any_mouse_down(|_, w, _| w.prevent_default())
                .hover(move |s| s.bg(colors.bg_hover).border_color(colors.border_hover).text_color(colors.fg_hover))
                .active(move |s| s.bg(colors.bg_active))
                .on_click(move |ev, w, cx| {
                    cx.stop_propagation();
                    cb(ev, w, cx);
                })
                .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                        cx.stop_propagation();
                        key_cb(&ClickEvent::default(), w, cx);
                    }
                });
        }
        el.test_support().into_any_element()
    }
}
