//! Pajamas safety & ergonomic directives (`v-safe-html`, `v-safe-link`, `v-gl-tooltip`, `v-gl-modal`).
//!
//! Centralizes `ammonia`-backed HTML5 sanitization (`sanitize_rich_html`) and enforces
//! mandatory `.on_link_click(safe_open_url)` + SSRF-guarded `.image_source(...)` on every
//! `TextView::html` created through [`safe_html_view`].

use std::sync::Arc;

use gpui_kit::{
    component::text::TextView,
    ElementId, Image, ImageFormat, ImageSource, SharedString, SharedUri,
    StatefulInteractiveElement,
};

use crate::gpui_app::markdown::is_safe_data_image_uri;
use crate::gpui_app::pajamas::components::{
    push_gl_toast, sanitize_gitlab_html, GlModal, GlToast, GlTooltip,
};
use crate::gpui_app::safe_url::{safe_open_url, validate_open_url};

/// Sanitize untrusted HTML with the HTML5 parser `ammonia`, stripping `<script>`, `<iframe>`,
/// `<svg>`/`<math>` foreign content, event handlers, non-`http(s)` URLs, and SSRF `<img>` targets.
pub fn sanitize_rich_html(raw_html: &str) -> String {
    sanitize_gitlab_html(raw_html)
}

/// Hardened `TextView::html` builder enforcing `ammonia` sanitization, `safe_open_url` link
/// handling, and SSRF-safe `.image_source(...)` (never forwarding remote URLs to GPUI's client).
pub fn safe_html_view(id: impl Into<ElementId>, raw_html: &str) -> TextView {
    let cleaned = sanitize_rich_html(raw_html);
    TextView::html(id, cleaned)
        .selectable(true)
        .on_link_click(|href, _, window, cx| {
            if let Err(err) = safe_open_url(href.as_ref()) {
                push_gl_toast(GlToast::warning(err), window, cx);
            }
        })
        .image_source(|uri: &SharedUri| {
            if is_safe_data_image_uri(uri.as_ref()) {
                ImageSource::from(uri.clone())
            } else {
                empty_image_source()
            }
        })
}

fn empty_image_source() -> ImageSource {
    const TRANSPARENT_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
        0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
        0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
        0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
        0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    ImageSource::Image(Arc::new(Image::from_bytes(ImageFormat::Png, TRANSPARENT_PNG.to_vec())))
}

/// Wrapper representing `ammonia`-sanitized HTML ready for [`safe_html_view`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeHtml(String);

impl SafeHtml {
    pub fn sanitize(raw_html: &str) -> Self { Self(sanitize_rich_html(raw_html)) }
    pub fn as_str(&self) -> &str { &self.0 }
    pub fn into_text_view(self, id: impl Into<ElementId>) -> TextView { safe_html_view(id, &self.0) }
}

/// Pajamas `v-safe-link` directive: attaches click navigation guarded by `safe_open_url`.
pub trait SafeLinkExt: StatefulInteractiveElement + Sized {
    fn gl_safe_link(self, href: impl Into<SharedString>) -> Self {
        let href = href.into();
        self.on_click(move |_, window, cx| {
            if let Err(err) = safe_open_url(href.as_ref()) {
                push_gl_toast(GlToast::warning(err), window, cx);
            }
        })
    }

    /// Check whether `href` passes the `v-safe-link` HTTP(S) host allowlist.
    fn is_safe_href(href: &str) -> bool {
        validate_open_url(href).is_ok()
    }
}

impl<E: StatefulInteractiveElement> SafeLinkExt for E {}

/// Ergonomic `@gitlab/ui` `v-gl-tooltip` directive attaching a Pajamas [`GlTooltip`].
pub trait WithGlTooltipExt: StatefulInteractiveElement + Sized {
    fn with_gl_tooltip(self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.tooltip(move |w, cx| GlTooltip::new(text.clone()).build(w, cx))
    }
}

impl<E: StatefulInteractiveElement> WithGlTooltipExt for E {}

/// Ergonomic `@gitlab/ui` `v-gl-modal` directive opening a [`GlModal`] on click.
pub trait WithGlModalTriggerExt: StatefulInteractiveElement + Sized {
    fn with_gl_modal_trigger(self, modal: GlModal) -> Self {
        self.on_click(move |_, window, cx| modal.clone().open(window, cx))
    }
}

impl<E: StatefulInteractiveElement> WithGlModalTriggerExt for E {}
