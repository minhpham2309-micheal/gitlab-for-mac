//! Unified Pajamas `GlToast` & `push_gl_toast` routed through `gpui_kit::component::notification`.
//!
//! Guarantees ZERO competing toast stacks: all existing `window.push_notification`
//! callers and new `push_gl_toast` callers share ONE root deferred notification
//! layer rendered cleanly above active dialogs.

use std::rc::Rc;

use gpui_kit::{
    component::{notification::Notification, WindowExt as _},
    div, px, Anchor, App, ClickEvent, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _,
};

use super::button_extras::GlCloseButton;

/// Pajamas maximum toast width (`586px` per `design.gitlab.com/components/toast`).
pub const GL_TOAST_MAX_WIDTH_PX: f32 = 586.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlToastVariant { #[default] Default, Info, Success, Warning, Danger }

impl GlToastVariant {
    const fn icon_name(self) -> Option<&'static str> {
        match self {
            Self::Default => None,
            Self::Info => Some("information-o"),
            Self::Success => Some("check-circle"),
            Self::Warning => Some("warning"),
            Self::Danger => Some("error"),
        }
    }
}

type ActionCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type CloseCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Builder for Pajamas toast messages routed through the unified notification stack.
#[derive(Clone)]
pub struct GlToast {
    message: SharedString,
    title: Option<SharedString>,
    variant: GlToastVariant,
    autohide: bool,
    action: Option<(SharedString, ActionCb)>,
    on_close: Option<CloseCb>,
}

impl GlToast {
    pub fn new(message: impl Into<SharedString>) -> Self {
        Self {
            message: message.into(),
            title: None,
            variant: GlToastVariant::Default,
            autohide: true,
            action: None,
            on_close: None,
        }
    }

    pub fn info(message: impl Into<SharedString>) -> Self { Self::new(message).variant(GlToastVariant::Info) }
    pub fn success(message: impl Into<SharedString>) -> Self { Self::new(message).variant(GlToastVariant::Success) }
    pub fn warning(message: impl Into<SharedString>) -> Self { Self::new(message).variant(GlToastVariant::Warning) }
    pub fn danger(message: impl Into<SharedString>) -> Self { Self::new(message).variant(GlToastVariant::Danger) }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self { self.title = Some(title.into()); self }
    pub fn variant(mut self, variant: GlToastVariant) -> Self { self.variant = variant; self }
    pub fn autohide(mut self, autohide: bool) -> Self { self.autohide = autohide; self }

    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(on_click)));
        self
    }

    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// Convert into a `gpui_kit::component::notification::Notification` with Pajamas styling.
    pub fn into_notification(self) -> Notification {
        self.into_notification_for_mode(false)
    }

    /// Convert into a Pajamas bottom-left dark-surface toast with an always-visible close button.
    pub fn into_notification_for_mode(self, dark: bool) -> Notification {
        let tk = |key: &str| require_token_color(key, dark);
        let bg = tk(token_keys::FEEDBACK_STRONG_BACKGROUND_COLOR);
        let fg = tk(token_keys::FEEDBACK_STRONG_TEXT_COLOR);
        let icon_fg = tk(token_keys::FEEDBACK_STRONG_ICON_COLOR);
        let link_fg = tk(token_keys::FEEDBACK_STRONG_LINK_COLOR);
        let (title, message, variant, action) = (self.title, self.message, self.variant, self.action);

        let mut note = Notification::new()
            .placement(Anchor::BottomLeft)
            .autohide(self.autohide)
            .bg(bg)
            .text_color(fg)
            .border_0()
            .rounded(BorderRadius::Lg.px())
            .py(px(SpacingScale::S5))
            .px(px(SpacingScale::S6))
            .max_w(px(GL_TOAST_MAX_WIDTH_PX))
            .shadow(ShadowLevel::Md.box_shadows(dark))
            .content(move |_this, _, cx| {
                let mut body = div().flex_1().min_w_0().flex().flex_col().gap(px(SpacingScale::S1));
                if let Some(t) = &title {
                    body = body.child(
                        div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight())
                            .text_color(fg).child(t.clone()),
                    );
                }
                body = body.child(
                    div().text_size(TypeScale::S300.px()).line_height(TypeScale::S300.line_height_px())
                        .text_color(fg).child(message.clone()),
                );
                let action_el = action.as_ref().map(|(label, cb)| {
                    let cb = cb.clone();
                    div()
                        .id("gl-toast-action")
                        .ml(px(SpacingScale::S5))
                        .px(px(SpacingScale::S3))
                        .py(px(SpacingScale::S2))
                        .cursor_pointer()
                        .text_size(TypeScale::S300.px())
                        .font_weight(FontWeightToken::Bold.weight())
                        .text_color(link_fg)
                        .hover(|s| s.underline())
                        .on_click(move |ev, w, cx| cb(ev, w, cx))
                        .child(label.clone())
                });
                let close_el = GlCloseButton::new("gl-toast-close")
                    .icon_color(fg)
                    .on_dark_surface(true)
                    .on_click(cx.listener(|this, _, w, cx| {
                        cx.stop_propagation();
                        this.dismiss(w, cx);
                    }))
                    .render(cx);
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SpacingScale::S3))
                    .children(variant.icon_name().map(|n| {
                        GlIcon::new(n).size(GlIconSize::Px16).color(icon_fg).build(cx)
                    }))
                    .child(body)
                    .children(action_el)
                    .child(div().ml(px(SpacingScale::S3)).flex_shrink_0().child(close_el))
                    .into_any_element()
            });

        if let Some(on_close) = self.on_close {
            note = note.on_close(move |w, cx| on_close(w, cx));
        }
        note
    }
}

/// Push a Pajamas toast onto the window's unified `gpui_kit::component::notification` layer.
pub fn push_gl_toast(toast: impl Into<GlToast>, window: &mut Window, cx: &mut App) {
    let dark = cx.pajamas_is_dark();
    window.push_notification(toast.into().into_notification_for_mode(dark), cx);
}

impl From<String> for GlToast {
    fn from(s: String) -> Self { Self::new(s) }
}

impl From<&str> for GlToast {
    fn from(s: &str) -> Self { Self::new(s.to_string()) }
}

impl From<SharedString> for GlToast {
    fn from(s: SharedString) -> Self { Self::new(s) }
}
