//! Hardened Pajamas `GlMarkdown` backed by HTML5 sanitizer `ammonia`, `safe_open_url`,
//! and SSRF-guarded image loading (`Standard` 16px & `Compact` 14px scales).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use ammonia::Builder as AmmoniaBuilder;
use gpui_kit::{
    div, px, AnyElement, App, ElementId, IntoElement as _, ParentElement as _, Styled as _,
};

use crate::gpui_app::markdown::{
    extract_image_sources, is_safe_markdown_image_uri, render_markdown_with_uploads,
    safe_markdown, MarkdownProjectContext,
};
use crate::gpui_app::pajamas::foundations::MarkdownScale;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

const SAFE_TAGS: &[&str] = &[
    "a", "blockquote", "br", "code", "del", "details", "div", "em", "h1", "h2", "h3", "h4", "h5",
    "h6", "hr", "img", "kbd", "li", "ol", "p", "pre", "span", "strong", "sub", "summary", "sup",
    "table", "tbody", "td", "th", "thead", "tr", "ul",
];

/// Sanitize raw HTML via `ammonia` with the GitLab-safe subset (`<details>`, `<table>`,
/// `<kbd>`, `<sub>`, `<sup>`, SSRF-filtered `<img>`, safe `<a>`) — reused by Phase 8 `SafeHtml`.
pub fn sanitize_gitlab_html(input: &str) -> String {
    let tags: HashSet<&str> = SAFE_TAGS.iter().copied().collect();
    let mut tag_attrs: HashMap<&str, HashSet<&str>> = HashMap::new();
    tag_attrs.insert("a", ["href", "title"].into_iter().collect());
    tag_attrs.insert("img", ["src", "alt", "width", "height"].into_iter().collect());
    tag_attrs.insert("details", ["open"].into_iter().collect());
    tag_attrs.insert("th", ["align", "colspan", "rowspan"].into_iter().collect());
    tag_attrs.insert("td", ["align", "colspan", "rowspan"].into_iter().collect());

    let mut builder = AmmoniaBuilder::empty();
    builder
        .tags(tags)
        .tag_attributes(tag_attrs)
        .url_schemes(["http", "https"].into_iter().collect())
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|element, attr, value| {
            if element == "img" && attr == "src" {
                let safe = value.starts_with("/uploads/") || is_safe_markdown_image_uri(value);
                if !safe {
                    return None;
                }
            }
            Some(Cow::Borrowed(value))
        });
    builder.clean(input).to_string()
}

/// Sanitize embedded HTML lines inside Markdown while preserving Markdown blockquotes & fences.
pub fn sanitize_markdown_source(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut in_fence = false;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            out.push_str(line);
            continue;
        }
        if !in_fence && line.contains('<') && line.contains('>') && !trimmed.starts_with('>') {
            let had_nl = line.ends_with('\n');
            out.push_str(&sanitize_gitlab_html(line.trim_end_matches('\n')));
            if had_nl {
                out.push('\n');
            }
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Extract image URLs from BOTH Markdown `![alt](url)` and HTML `<img src="...">` tags.
pub fn extract_all_image_sources(markdown: &str) -> Vec<String> {
    let mut out = extract_image_sources(markdown);
    let lower = markdown.to_ascii_lowercase();
    let mut offset = 0usize;
    while let Some(pos) = lower[offset..].find("<img") {
        let start = offset + pos;
        let Some(tag_end) = lower[start..].find('>') else { break };
        let tag_orig = &markdown[start..start + tag_end];
        let tag_low = &lower[start..start + tag_end];
        if let Some(src_pos) = tag_low.find("src=") {
            let after = tag_orig[src_pos + 4..].trim_start();
            let candidate = if let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') {
                after[1..].split(q).next().unwrap_or("")
            } else {
                after.split_whitespace().next().unwrap_or("")
            };
            let trimmed = candidate.trim();
            if !trimmed.is_empty() && !out.iter().any(|s| s == trimmed) {
                out.push(trimmed.to_string());
            }
        }
        offset = start + tag_end + 1;
    }
    out
}

/// Hardened Pajamas Markdown viewer supporting `Standard` (16px) & `Compact` (14px) scales.
pub struct GlMarkdown {
    id: ElementId,
    source: String,
    scale: MarkdownScale,
    context: MarkdownProjectContext,
    offline_only: bool,
}

impl GlMarkdown {
    pub fn new(id: impl Into<ElementId>, source: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            scale: MarkdownScale::Standard,
            context: MarkdownProjectContext::default(),
            offline_only: false,
        }
    }

    pub fn scale(mut self, scale: MarkdownScale) -> Self { self.scale = scale; self }
    pub fn context(mut self, ctx: MarkdownProjectContext) -> Self { self.context = ctx; self }
    pub fn offline_only(mut self, offline: bool) -> Self { self.offline_only = offline; self }

    pub fn render(self, cx: &mut App) -> AnyElement {
        let sanitized = sanitize_markdown_source(&self.source);
        let t = cx.pajamas();
        let body_px = px(self.scale.body_px());
        let inner: AnyElement = if self.offline_only {
            safe_markdown(self.id, sanitized, MarkdownProjectContext::default()).into_any_element()
        } else {
            let id_str = self.id.to_string();
            render_markdown_with_uploads(id_str, sanitized, self.context, cx).into_any_element()
        };
        div()
            .w_full()
            .text_size(body_px)
            .text_color(t.text_default.hsla())
            .child(inner)
            .into_any_element()
    }
}
