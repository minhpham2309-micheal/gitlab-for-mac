//! Unified Pajamas `GlToast` & `push_gl_toast` routed through `gpui_kit::component::notification`.
//!
//! Guarantees ZERO competing toast stacks: all existing `window.push_notification`
//! callers and new `push_gl_toast` callers share ONE root deferred notification
//! layer rendered cleanly above active dialogs.

use std::rc::Rc;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        notification::{Notification, NotificationType},
        Sizable as _, WindowExt as _,
    },
    px, App, ClickEvent, SharedString, Styled as _, Window,
};

/// Pajamas maximum toast width (`586px` per `design.gitlab.com/components/toast`).
pub const GL_TOAST_MAX_WIDTH_PX: f32 = 586.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlToastVariant { #[default] Default, Info, Success, Warning, Danger }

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

    /// Convert into a `gpui_kit::component::notification::Notification` styled with Pajamas width cap.
    pub fn into_notification(self) -> Notification {
        let mut note = Notification::new()
            .message(self.message)
            .autohide(self.autohide)
            .max_w(px(GL_TOAST_MAX_WIDTH_PX));
        if let Some(title) = self.title {
            note = note.title(title);
        }
        note = match self.variant {
            GlToastVariant::Default => note,
            GlToastVariant::Info => note.with_type(NotificationType::Info),
            GlToastVariant::Success => note.with_type(NotificationType::Success),
            GlToastVariant::Warning => note.with_type(NotificationType::Warning),
            GlToastVariant::Danger => note.with_type(NotificationType::Error),
        };
        if let Some((label, cb)) = self.action {
            note = note.action(move |_, _, _| {
                let cb = cb.clone();
                Button::new("gl-toast-action")
                    .ghost()
                    .xsmall()
                    .label(label.clone())
                    .on_click(move |ev, w, cx| cb(ev, w, cx))
            });
        }
        if let Some(on_close) = self.on_close {
            note = note.on_close(move |w, cx| on_close(w, cx));
        }
        note
    }
}

/// Push a Pajamas toast onto the window's unified `gpui_kit::component::notification` layer.
pub fn push_gl_toast(toast: impl Into<GlToast>, window: &mut Window, cx: &mut App) {
    window.push_notification(toast.into().into_notification(), cx);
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
