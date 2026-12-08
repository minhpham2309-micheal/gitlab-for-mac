//! Hardened Pajamas `GlLink` (`inline` underlined, hover underline, `show_external_icon`, `Mention` `px:2 rounded:4`).

use std::rc::Rc;

use gpui_kit::{
    base::Link as BaseLink, div, px, AnyElement, App, ClickEvent, ElementId, FocusHandle,
    InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, GlIcon, GlIconSize, SpacingScale,
};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys as k, ActivePajamasTokens as _, PajamasTokens,
};
use crate::gpui_app::safe_url::{safe_open_url, validate_open_url};

use super::keyed_focus_handle;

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
    show_external_icon: bool,
    current_user_mention: bool,
    focus_handle: Option<FocusHandle>,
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
            show_external_icon: false,
            current_user_mention: false,
            focus_handle: None,
            open_override: None,
            on_activate: None,
        }
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self { self.href = Some(href.into()); self }
    pub fn variant(mut self, variant: GlLinkVariant) -> Self { self.variant = variant; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn show_external_icon(mut self, show: bool) -> Self { self.show_external_icon = show; self }
    pub fn current_user_mention(mut self, current: bool) -> Self { self.current_user_mention = current; self }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }

    /// Inject a custom validated opener (for example in unit/integration tests).
    pub fn open_with(mut self, f: impl Fn(&str, &ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.open_override = Some(Rc::new(f));
        self
    }

    pub fn on_activate(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }

    pub fn render_focusable(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let fh = keyed_focus_handle(&self.id, "fh", self.focus_handle.take(), window, cx);
        self.focus_handle(fh).render(cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let custom_opener = self.open_override;
        let hover_link_fg = require_token_color(if dark { k::COLOR_BLUE_100 } else { k::COLOR_BLUE_800 }, dark);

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

        if let Some(href) = self.href { link = link.href(href); }
        if let Some(cb) = self.on_activate { link = link.on_activate(move |ev, w, cx| cb(ev, w, cx)); }

        let icon_color = match self.variant {
            GlLinkVariant::Inline => {
                link = link.text_color(t.text_link.hsla()).underline();
                t.text_link.hsla()
            }
            GlLinkVariant::Meta => {
                link = link.text_color(t.text_subtle.hsla());
                t.text_subtle.hsla()
            }
            GlLinkVariant::Unstyled => {
                link = link.text_color(t.text_default.hsla());
                t.text_default.hsla()
            }
            GlLinkVariant::Mention => {
                let (bg_k, fg_k) = if self.current_user_mention {
                    (k::LINK_MENTION_BACKGROUND_COLOR_CURRENT, k::LINK_MENTION_TEXT_COLOR_CURRENT)
                } else {
                    (k::LINK_MENTION_BACKGROUND_COLOR_DEFAULT, k::LINK_MENTION_TEXT_COLOR_DEFAULT)
                };
                let bg = require_token_color(bg_k, dark);
                let fg = require_token_color(fg_k, dark);
                link = link.px(px(SpacingScale::S1)).rounded(BorderRadius::Md.px()).bg(bg).text_color(fg);
                fg
            }
        };

        if let Some(fh) = &self.focus_handle {
            link = link.track_focus(fh).focus(move |s| s.shadow(FocusRing::shadows(dark)));
        }

        let mut content = div().flex().items_center().gap(px(SpacingScale::S1)).child(self.label);
        if self.show_external_icon {
            content = content.child(GlIcon::new("external-link").size(GlIconSize::Px12).color(icon_color).build(cx));
        }

        if self.disabled {
            link = link.text_color(t.text_disabled.hsla());
        } else {
            let is_unstyled = self.variant == GlLinkVariant::Unstyled;
            let is_inline = self.variant == GlLinkVariant::Inline;
            link = link.cursor_pointer().hover(move |s| {
                let s = if is_unstyled { s } else { s.underline() };
                if is_inline { s.text_color(hover_link_fg) } else { s }
            });
        }
        link.child(content).into_any_element()
    }
}
