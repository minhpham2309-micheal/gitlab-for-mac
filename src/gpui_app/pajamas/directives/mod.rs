//! Pajamas Directives (5 `nav.json` directives + 2 `@gitlab/ui` builder directives):
//! `HoverLoadExt`, `OutsideClickExt`, `ResizeObserverExt`, `SafeHtml`/`safe_html_view`,
//! `SafeLinkExt`, `WithGlTooltipExt`, and `WithGlModalTriggerExt`.

pub mod interaction;
pub mod safety;

#[cfg(test)]
mod tests;

pub use self::interaction::{HoverLoadExt, OutsideClickExt, ResizeObserverExt};
pub use self::safety::{
    safe_html_view, sanitize_rich_html, SafeHtml, SafeLinkExt, WithGlModalTriggerExt,
    WithGlTooltipExt,
};
