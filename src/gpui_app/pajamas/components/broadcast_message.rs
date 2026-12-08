//! Pajamas `GlBroadcastMessage` across all 10 official broadcast themes (41 tokens).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{require_token_color, ActivePajamasTokens as _};

use super::{button_extras::GlCloseButton, child_id};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlBroadcastType { #[default] Banner, Notification }

/// All 10 official Pajamas broadcast message color themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlBroadcastTheme {
    #[default]
    Indigo,
    LightIndigo,
    Blue,
    LightBlue,
    Green,
    LightGreen,
    Red,
    LightRed,
    Dark,
    Light,
}

impl GlBroadcastTheme {
    pub const ALL: [Self; 10] = [
        Self::Indigo, Self::LightIndigo, Self::Blue, Self::LightBlue, Self::Green,
        Self::LightGreen, Self::Red, Self::LightRed, Self::Dark, Self::Light,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Indigo => "indigo",
            Self::LightIndigo => "lightindigo",
            Self::Blue => "blue",
            Self::LightBlue => "lightblue",
            Self::Green => "green",
            Self::LightGreen => "lightgreen",
            Self::Red => "red",
            Self::LightRed => "lightred",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn colors(self, dark: bool) -> (Hsla, Hsla, Hsla) {
        let slug = self.slug();
        let bg = require_token_color(&format!("broadcast.banner.background.color.{slug}"), dark);
        let border = require_token_color(&format!("broadcast.banner.border.color.{slug}"), dark);
        let fg = require_token_color(&format!("broadcast.banner.text.color.{slug}"), dark);
        (bg, border, fg)
    }

    pub fn icon_color(self, dark: bool) -> Hsla {
        require_token_color(&format!("broadcast.banner.icon.color.{}", self.slug()), dark)
    }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas instance-wide broadcast banner or floating notification message.
#[derive(Clone)]
pub struct GlBroadcastMessage {
    id: ElementId,
    message: SharedString,
    kind: GlBroadcastType,
    theme: GlBroadcastTheme,
    icon: SharedString,
    dismissible: bool,
    on_dismiss: Option<ClickCb>,
}

impl GlBroadcastMessage {
    pub fn new(id: impl Into<ElementId>, message: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            message: message.into(),
            kind: GlBroadcastType::Banner,
            theme: GlBroadcastTheme::Indigo,
            icon: SharedString::from("bullhorn"),
            dismissible: true,
            on_dismiss: None,
        }
    }

    pub fn kind(mut self, kind: GlBroadcastType) -> Self { self.kind = kind; self }
    pub fn theme(mut self, theme: GlBroadcastTheme) -> Self { self.theme = theme; self }
    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self { self.icon = icon.into(); self }
    pub fn dismissible(mut self, d: bool) -> Self { self.dismissible = d; self }
    pub fn on_dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let is_notification = self.kind == GlBroadcastType::Notification;
        let (bg, border, fg, icon_fg, close_fg) = if is_notification {
            (
                t.bg_overlap.hsla(),
                t.border_default.hsla(),
                t.text_default.hsla(),
                t.icon_default.hsla(),
                t.icon_subtle.hsla(),
            )
        } else {
            let (bg, border, fg) = self.theme.colors(dark);
            let icon_fg = self.theme.icon_color(dark);
            (bg, border, fg, icon_fg, icon_fg)
        };

        // Pajamas notification broadcast messages are always dismissible.
        let show_close = is_notification || self.dismissible;
        let close_el = show_close.then(|| {
            let mut btn = GlCloseButton::new(child_id(&self.id, "close")).icon_color(close_fg);
            if let Some(cb) = self.on_dismiss {
                btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx));
            }
            btn.render(cx)
        });

        let mut el = div()
            .id(self.id)
            .py(px(SpacingScale::S5))
            .pl(px(SpacingScale::S5))
            .pr(px(SpacingScale::S4))
            .bg(bg)
            .text_color(fg)
            .text_size(TypeScale::S300.px())
            .line_height(TypeScale::S300.line_height_px())
            .flex()
            .items_start()
            .gap(px(SpacingScale::S5))
            .child(div().pt(px(2.0)).child(GlIcon::new(self.icon).size(GlIconSize::Px16).color(icon_fg).build(cx)))
            .child(div().flex_1().min_w_0().child(self.message))
            .children(close_el);

        el = match self.kind {
            GlBroadcastType::Banner => el.w_full().border_b_1().border_color(border),
            GlBroadcastType::Notification => el
                .w(px(300.0))
                .border_1()
                .border_color(border)
                .rounded(BorderRadius::Md.px())
                .shadow(ShadowLevel::Md.box_shadows(dark)),
        };
        el.into_any_element()
    }
}
