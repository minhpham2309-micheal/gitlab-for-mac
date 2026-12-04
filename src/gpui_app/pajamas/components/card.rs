//! Pajamas `GlCard` container (header, body, footer) driven by compiled tokens.

use gpui_kit::{
    div, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, SpacingScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Pajamas structured card container with optional header and footer bands.
pub struct GlCard {
    id: Option<ElementId>,
    header: Option<AnyElement>,
    body: Vec<AnyElement>,
    footer: Option<AnyElement>,
}

impl Default for GlCard {
    fn default() -> Self { Self::new() }
}

impl GlCard {
    pub fn new() -> Self {
        Self { id: None, header: None, body: Vec::new(), footer: None }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self { self.id = Some(id.into()); self }
    pub fn header(mut self, el: impl IntoElement) -> Self { self.header = Some(el.into_any_element()); self }
    pub fn child(mut self, el: impl IntoElement) -> Self { self.body.push(el.into_any_element()); self }
    pub fn children(mut self, iter: impl IntoIterator<Item = AnyElement>) -> Self {
        self.body.extend(iter);
        self
    }
    pub fn footer(mut self, el: impl IntoElement) -> Self { self.footer = Some(el.into_any_element()); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let header_el = self.header.map(|h| {
            div()
                .w_full()
                .px(px(SpacingScale::S5))
                .py(px(SpacingScale::S4))
                .bg(t.bg_subtle.hsla())
                .border_b_1()
                .border_color(t.border_default.hsla())
                .child(h)
        });
        let footer_el = self.footer.map(|f| {
            div()
                .w_full()
                .px(px(SpacingScale::S5))
                .py(px(SpacingScale::S4))
                .bg(t.bg_subtle.hsla())
                .border_t_1()
                .border_color(t.border_default.hsla())
                .child(f)
        });

        let body_el = div()
            .w_full()
            .p(px(SpacingScale::S5))
            .flex()
            .flex_col()
            .gap(px(SpacingScale::S3))
            .children(self.body);

        let card = div()
            .w_full()
            .rounded(BorderRadius::Lg.px())
            .border_1()
            .border_color(t.border_default.hsla())
            .bg(t.bg_default.hsla())
            .overflow_hidden()
            .flex()
            .flex_col()
            .children(header_el)
            .child(body_el)
            .children(footer_el);

        if let Some(id) = self.id {
            card.id(id).into_any_element()
        } else {
            card.into_any_element()
        }
    }
}
