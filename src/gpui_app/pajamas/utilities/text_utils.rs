//! Pajamas text & slice utilities: `GlFriendlyWrap`, `GlIntersperse`, and `GlSprintf`.

use std::collections::HashMap;

use gpui_kit::{div, AnyElement, IntoElement, ParentElement as _, SharedString, Styled as _};

/// Zero-width space break opportunity inserted by [`friendly_wrap_text`].
pub const ZERO_WIDTH_SPACE: char = '\u{200B}';

/// Insert soft break points (`\u{200B}`) after `/`, `_`, `-`, and `.` for long paths or URLs.
pub fn friendly_wrap_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for ch in input.chars() {
        out.push(ch);
        if matches!(ch, '/' | '_' | '-' | '.') {
            out.push(ZERO_WIDTH_SPACE);
        }
    }
    out
}

/// Pajamas `GlFriendlyWrap` inserting zero-width soft wrap points into long paths/URLs.
pub struct GlFriendlyWrap {
    text: SharedString,
}

impl GlFriendlyWrap {
    pub fn new(text: impl Into<SharedString>) -> Self { Self { text: text.into() } }
    pub fn wrapped(&self) -> String { friendly_wrap_text(&self.text) }
    pub fn render(self) -> AnyElement { div().child(friendly_wrap_text(&self.text)).into_any_element() }
}

/// Pajamas `GlIntersperse` inserting separator & optional final-separator elements between items.
pub struct GlIntersperse {
    items: Vec<AnyElement>,
    separator: SharedString,
    last_separator: Option<SharedString>,
}

impl GlIntersperse {
    pub fn new(items: Vec<AnyElement>) -> Self {
        Self { items, separator: ", ".into(), last_separator: None }
    }
    pub fn separator(mut self, sep: impl Into<SharedString>) -> Self { self.separator = sep.into(); self }
    pub fn last_separator(mut self, sep: impl Into<SharedString>) -> Self {
        self.last_separator = Some(sep.into()); self
    }

    pub fn render(self) -> AnyElement {
        let len = self.items.len();
        let mut row = div().flex().items_center().flex_wrap();
        for (ix, item) in self.items.into_iter().enumerate() {
            if ix > 0 {
                let sep = if ix + 1 == len {
                    self.last_separator.clone().unwrap_or_else(|| self.separator.clone())
                } else {
                    self.separator.clone()
                };
                row = row.child(div().child(sep));
            }
            row = row.child(item);
        }
        row.into_any_element()
    }
}

/// Parsed segment produced from a `GlSprintf` template containing ``%{slot}`` placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SprintfSegment {
    Literal(String),
    Slot(String),
}

/// Parse a message template containing ``%{name}`` placeholders into ordered segments.
pub fn parse_sprintf_segments(template: &str) -> Vec<SprintfSegment> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find("%{") {
        if start > 0 { out.push(SprintfSegment::Literal(rest[..start].to_string())); }
        let after = &rest[start + 2..];
        if let Some(end) = after.find('}') {
            let name = &after[..end];
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                out.push(SprintfSegment::Slot(name.to_string()));
                rest = &after[end + 1..];
                continue;
            }
        }
        out.push(SprintfSegment::Literal("%{".to_string()));
        rest = after;
    }
    if !rest.is_empty() { out.push(SprintfSegment::Literal(rest.to_string())); }
    out
}

/// Type-safe Pajamas `GlSprintf` interpolating rich GPUI child elements into ``%{slot}`` templates.
pub struct GlSprintf {
    template: SharedString,
    slots: HashMap<String, AnyElement>,
}

impl GlSprintf {
    pub fn new(template: impl Into<SharedString>) -> Self {
        Self { template: template.into(), slots: HashMap::new() }
    }

    /// Bind a rich GPUI element to the named placeholder ``%{name}``.
    pub fn slot(mut self, name: impl Into<String>, el: impl IntoElement) -> Self {
        self.slots.insert(name.into(), el.into_any_element());
        self
    }

    pub fn render(mut self) -> AnyElement {
        let mut row = div().flex().items_center().flex_wrap();
        for seg in parse_sprintf_segments(&self.template) {
            match seg {
                SprintfSegment::Literal(lit) => row = row.child(div().child(lit)),
                SprintfSegment::Slot(name) => {
                    if let Some(el) = self.slots.remove(&name) {
                        row = row.child(el);
                    } else {
                        row = row.child(div().child(format!("%{{{name}}}")));
                    }
                }
            }
        }
        row.into_any_element()
    }
}
