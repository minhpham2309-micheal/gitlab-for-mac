//! Hardened Pajamas `GlMarkdown` backed by HTML5 sanitizer `ammonia`, `safe_open_url`,
//! and SSRF-guarded image loading (`Standard` 16px & `Compact` 14px scales).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use ammonia::Builder as AmmoniaBuilder;
use gpui_kit::{
    component::{highlighter::HighlightTheme, text::TextViewStyle},
    div, px, AnyElement, App, ElementId, HighlightStyle, IntoElement as _, ParentElement as _,
    SharedString, StyleRefinement, Styled as _,
};

use crate::gpui_app::fonts::{GITLAB_MONO_FONT, GITLAB_SANS_FONT};
use crate::gpui_app::markdown::{
    extract_image_sources, is_safe_markdown_image_uri, prefetch_markdown_uploads, safe_markdown,
    MarkdownProjectContext,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, HeadingLevel, MarkdownScale, SpacingScale,
};
use crate::gpui_app::pajamas::tokens::{ActivePajamasTokens as _, PajamasTokens};
use crate::gpui_app::safe_url::safe_open_url;

use super::button::{GlButton, GlButtonCategory, GlButtonSize};

const SAFE_TAGS: &[&str] = &[
    "a", "blockquote", "br", "code", "del", "details", "div", "em", "h1", "h2", "h3", "h4", "h5",
    "h6", "hr", "img", "kbd", "li", "ol", "p", "pre", "span", "strong", "sub", "summary", "sup",
    "table", "tbody", "td", "th", "thead", "tr", "ul",
];

/// Sanitize raw HTML via `ammonia` with the GitLab-safe subset (`<details>`, `<table>`,
/// `<kbd>`, `<sub>`, `<sup>`, SSRF-filtered `<img>`, safe `<a>`) — reused by Phase 8 `SafeHtml`.
pub fn sanitize_gitlab_html(input: &str) -> String {
    let tags: HashSet<&str> = SAFE_TAGS.iter().copied().collect();
    let tag_attrs: HashMap<&str, HashSet<&str>> = HashMap::from([
        ("a", HashSet::from(["href", "title"])),
        ("img", HashSet::from(["src", "alt", "width", "height"])),
        ("details", HashSet::from(["open"])),
        ("th", HashSet::from(["align", "colspan", "rowspan"])),
        ("td", HashSet::from(["align", "colspan", "rowspan"])),
    ]);

    let mut builder = AmmoniaBuilder::empty();
    builder
        .tags(tags)
        .tag_attributes(tag_attrs)
        .url_schemes(["http", "https"].into_iter().collect())
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|element, attr, value| {
            if element == "img" && attr == "src" && !value.starts_with("/uploads/") && !is_safe_markdown_image_uri(value) {
                return None;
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
            out.push_str(&sanitize_gitlab_html(line.trim_end_matches('\n')));
            if line.ends_with('\n') {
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
        if let Some(src_pos) = lower[start..start + tag_end].find("src=") {
            let after = markdown[start + src_pos + 4..start + tag_end].trim_start();
            let candidate = if let Some(q) = after.chars().next().filter(|&c| c == '"' || c == '\'') {
                after[1..].split(q).next().unwrap_or("")
            } else {
                after.split_whitespace().next().unwrap_or("")
            }
            .trim();
            if !candidate.is_empty() && !out.iter().any(|s| s == candidate) {
                out.push(candidate.to_string());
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
            id: id.into(), source: source.into(), scale: MarkdownScale::Standard,
            context: MarkdownProjectContext::default(), offline_only: false,
        }
    }

    pub fn scale(mut self, scale: MarkdownScale) -> Self { self.scale = scale; self }
    pub fn context(mut self, ctx: MarkdownProjectContext) -> Self { self.context = ctx; self }
    pub fn offline_only(mut self, offline: bool) -> Self { self.offline_only = offline; self }

    pub fn render(self, cx: &mut App) -> AnyElement {
        let sanitized = sanitize_markdown_source(&self.source);
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let line_height_px = px(match self.scale {
            MarkdownScale::Standard => 24.0,
            MarkdownScale::Compact => 20.0,
        });
        let tv_style = pajamas_markdown_style(self.scale, dark);
        let ctx = if self.offline_only { MarkdownProjectContext::default() } else { self.context };
        let failed = if self.offline_only { Vec::new() } else { prefetch_markdown_uploads(&sanitized, &ctx, cx) };
        let fb = (!failed.is_empty()).then(|| {
            let id_str = self.id.to_string();
            div().flex().flex_wrap().gap(px(SpacingScale::S2)).pt(px(SpacingScale::S2)).children(
                failed.into_iter().enumerate().map(|(ix, (path, web))| {
                    let label = path.rsplit('/').next().unwrap_or(&path).to_string();
                    GlButton::new(SharedString::from(format!("{id_str}-upfb-{ix}")))
                        .icon("paperclip").label(label).category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                        .on_click(move |_, _, _| { let _ = safe_open_url(&web); })
                        .render(cx)
                }),
            )
        });
        let md_el = safe_markdown(self.id, sanitized, ctx).style(tv_style);
        div()
            .w_full().font_family(GITLAB_SANS_FONT).text_size(px(self.scale.body_px()))
            .line_height(line_height_px).text_color(t.text_default.hsla())
            .flex().flex_col().gap(px(SpacingScale::S2))
            .child(md_el)
            .children(fb)
            .into_any_element()
    }
}

fn pajamas_markdown_style(scale: MarkdownScale, dark: bool) -> TextViewStyle {
    let t = PajamasTokens::for_mode(dark);
    let (border, subtle) = (t.border_default.hsla(), t.bg_subtle.hsla());
    let mut style = TextViewStyle::default()
        .heading_font_size(move |level, _| {
            let h = match level {
                1 => HeadingLevel::H1, 2 => HeadingLevel::H2, 3 => HeadingLevel::H3,
                4 => HeadingLevel::H4, 5 => HeadingLevel::H5, _ => HeadingLevel::H6,
            };
            px(scale.heading_px(h))
        })
        .code_block(
            StyleRefinement::default()
                .font_family(GITLAB_MONO_FONT).bg(subtle).border_1().border_color(border)
                .rounded(BorderRadius::Md.px()).p(px(SpacingScale::S4)),
        )
        .inline_code(HighlightStyle {
            background_color: Some(t.bg_strong.hsla()),
            color: Some(t.text_default.hsla()),
            ..Default::default()
        })
        .table(StyleRefinement::default().border_color(border))
        .table_head(StyleRefinement::default().bg(subtle).text_color(t.text_heading.hsla()))
        .table_cell(StyleRefinement::default().px(px(SpacingScale::S4)).py(px(SpacingScale::S3)).border_color(border));
    style.heading_base_font_size = px(scale.body_px());
    style.highlight_theme = if dark { HighlightTheme::default_dark() } else { HighlightTheme::default_light() };
    style.is_dark = dark;
    style
}
