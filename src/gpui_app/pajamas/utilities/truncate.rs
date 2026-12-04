//! Pajamas `GlTruncate` (`Start | Middle | End` + auto `GlTooltip`) and `GlTruncateText`
//! (clamped preview + animated `Show more` / `Show less` via `GlCollapse`).

use gpui_kit::{
    div, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{
    GlButton, GlButtonSize, GlButtonVariant, GlCollapse, GlTooltip,
};
use crate::gpui_app::pajamas::foundations::{SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Ellipsis placement mode for [`GlTruncate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTruncatePosition { Start, Middle, #[default] End }

/// Unicode-safe character-boundary truncation returning `(display_text, was_truncated)`.
pub fn truncate_text(text: &str, max_chars: usize, pos: GlTruncatePosition) -> (String, bool) {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return (text.to_string(), false);
    }
    if max_chars <= 1 {
        return ("\u{2026}".to_string(), true);
    }
    let keep = max_chars - 1;
    let out = match pos {
        GlTruncatePosition::End => {
            let head: String = chars[..keep].iter().collect();
            format!("{head}\u{2026}")
        }
        GlTruncatePosition::Start => {
            let tail: String = chars[chars.len() - keep..].iter().collect();
            format!("\u{2026}{tail}")
        }
        GlTruncatePosition::Middle => {
            let head_len = keep.div_ceil(2);
            let tail_len = keep - head_len;
            let head: String = chars[..head_len].iter().collect();
            let tail: String = chars[chars.len() - tail_len..].iter().collect();
            format!("{head}\u{2026}{tail}")
        }
    };
    (out, true)
}

/// Pajamas single-line truncating text attaching a `GlTooltip` automatically ONLY when truncated.
pub struct GlTruncate {
    id: ElementId,
    text: SharedString,
    max_chars: usize,
    position: GlTruncatePosition,
    with_tooltip: bool,
}

impl GlTruncate {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>, max_chars: usize) -> Self {
        Self { id: id.into(), text: text.into(), max_chars, position: GlTruncatePosition::End, with_tooltip: true }
    }
    pub fn position(mut self, pos: GlTruncatePosition) -> Self { self.position = pos; self }
    pub fn with_tooltip(mut self, enabled: bool) -> Self { self.with_tooltip = enabled; self }

    pub fn render(self, cx: &App) -> AnyElement {
        let (display, truncated) = truncate_text(&self.text, self.max_chars, self.position);
        let full = self.text;
        let mut el = div()
            .id(self.id)
            .text_size(TypeScale::S300.px())
            .text_color(cx.pajamas().text_default.hsla())
            .child(display);
        if truncated && self.with_tooltip {
            el = el.tooltip(move |w, cx| GlTooltip::new(full.clone()).build(w, cx));
        }
        el.into_any_element()
    }
}

/// Multi-line text preview with animated `Show more` / `Show less` reveal via `GlCollapse`.
pub struct GlTruncateText {
    id: ElementId,
    text: SharedString,
    preview_chars: usize,
    show_more_label: SharedString,
    show_less_label: SharedString,
}

impl GlTruncateText {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), text: text.into(), preview_chars: 180,
            show_more_label: "Show more".into(), show_less_label: "Show less".into(),
        }
    }
    pub fn preview_chars(mut self, chars: usize) -> Self { self.preview_chars = chars.max(16); self }
    pub fn labels(mut self, more: impl Into<SharedString>, less: impl Into<SharedString>) -> Self {
        self.show_more_label = more.into(); self.show_less_label = less.into(); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let chars: Vec<char> = self.text.chars().collect();
        if chars.len() <= self.preview_chars {
            return div().id(self.id).text_size(TypeScale::S300.px())
                .text_color(t.text_default.hsla()).child(self.text).into_any_element();
        }

        let st_id = ElementId::NamedChild(self.id.clone().into(), "expanded".into());
        let exp_state = window.use_keyed_state(st_id, cx, |_, _| false);
        let expanded = *exp_state.read(cx);

        let head: String = chars[..self.preview_chars].iter().collect();
        let rest: String = chars[self.preview_chars..].iter().collect();
        let toggle_label = if expanded { self.show_less_label } else { self.show_more_label };
        let st_click = exp_state;

        let col_id = ElementId::NamedChild(self.id.clone().into(), "rest".into());
        let btn_id = ElementId::NamedChild(self.id.clone().into(), "toggle".into());

        div()
            .id(self.id).flex().flex_col().gap(px(SpacingScale::S1))
            .text_size(TypeScale::S300.px()).text_color(t.text_default.hsla())
            .child(if expanded { head } else { format!("{head}\u{2026}") })
            .child(GlCollapse::new(col_id, expanded, div().child(rest)).render(window, cx))
            .child(
                div().flex().items_center().child(
                    GlButton::new(btn_id).label(toggle_label).variant(GlButtonVariant::Link)
                        .size(GlButtonSize::Small)
                        .on_click(move |_, _, cx| st_click.update(cx, |e, cx| { *e = !*e; cx.notify(); }))
                        .render(cx),
                ),
            )
            .into_any_element()
    }
}
