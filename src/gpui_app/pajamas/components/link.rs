//! Hardened Pajamas `GlLink` built strictly on `gpui_kit::base::Link` + `safe_open_url`.
//!
//! Forbids `gpui_kit::component::link::Link` and direct `cx.open_url`. Disabled
//! links ignore both pointer and keyboard activation.

use std::rc::Rc;

use gpui_kit::{
    base::Link as BaseLink, px, AnyElement, App, ClickEvent, ElementId, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, SpacingScale};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _, PajamasTokens};
use crate::gpui_app::safe_url::{safe_open_url, validate_open_url};

/// Official Pajamas link visual styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlLinkVariant {
    #[default]
    Inline,
    Meta,
    Mention,
    Unstyled,
}

type OpenHandler = Rc<dyn Fn(&str, &ClickEvent, &mut Window, &mut App)>;
type ActivateHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Hardened Pajamas link primitive routing every external href through [`safe_open_url`].
#[derive(Clone)]
pub struct GlLink {
    id: ElementId,
    label: SharedString,
    href: Option<SharedString>,
    variant: GlLinkVariant,
    disabled: bool,
    current_user_mention: bool,
    open_override: Option<OpenHandler>,
    on_activate: Option<ActivateHandler>,
}

impl GlLink {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            href: None,
            variant: GlLinkVariant::Inline,
            disabled: false,
            current_user_mention: false,
            open_override: None,
            on_activate: None,
        }
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self { self.href = Some(href.into()); self }
    pub fn variant(mut self, variant: GlLinkVariant) -> Self { self.variant = variant; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn current_user_mention(mut self, current: bool) -> Self { self.current_user_mention = current; self }

    /// Inject a custom validated opener (for example in unit/integration tests).
    pub fn open_with(mut self, f: impl Fn(&str, &ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.open_override = Some(Rc::new(f));
        self
    }

    pub fn on_activate(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let custom_opener = self.open_override;

        let mut link = BaseLink::new(self.id)
            .disabled(self.disabled)
            .open_with(move |url, ev, w, cx| {
                if validate_open_url(url).is_err() {
                    return;
                }
                if let Some(ref opener) = custom_opener {
                    opener(url, ev, w, cx);
                } else {
                    let _ = safe_open_url(url);
                }
            });

        if let Some(href) = self.href {
            link = link.href(href);
        }
        if let Some(cb) = self.on_activate {
            link = link.on_activate(move |ev, w, cx| cb(ev, w, cx));
        }

        link = match self.variant {
            GlLinkVariant::Inline => link.text_color(t.text_link.hsla()),
            GlLinkVariant::Meta => link.text_color(t.text_subtle.hsla()),
            GlLinkVariant::Unstyled => link.text_color(t.text_default.hsla()),
            GlLinkVariant::Mention => {
                let (bg_k, fg_k) = if self.current_user_mention {
                    ("link.mention.background.color.current", "link.mention.text.color.current")
                } else {
                    ("link.mention.background.color.default", "link.mention.text.color.default")
                };
                let bg = token_color(bg_k, dark).unwrap_or_else(|| t.status_info_bg.hsla());
                let fg = token_color(fg_k, dark).unwrap_or_else(|| t.status_info_text.hsla());
                link.px(px(SpacingScale::S2))
                    .rounded(BorderRadius::Sm.px())
                    .bg(bg)
                    .text_color(fg)
            }
        };

        if self.disabled {
            link = link.opacity(0.5);
        } else {
            link = link.cursor_pointer();
        }
        link.child(self.label).into_any_element()
    }
}
