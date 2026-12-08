//! Pajamas `GlCard` container (modern nested `bg-strong` shell + `bg-default` body).

use gpui_kit::{
    div, px, transparent_black, AnyElement, App, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Pajamas structured card container with borderless header/footer and nested body surface.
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
                .px(px(SpacingScale::S3))
                .pt(px(SpacingScale::S2))
                .pb(px(SpacingScale::S3))
                .my(px(SpacingScale::S1))
                .text_color(t.text_heading.hsla())
                .child(h)
        });
        let footer_el = self.footer.map(|f| {
            div()
                .w_full()
                .px(px(SpacingScale::S3))
                .pt(px(SpacingScale::S3))
                .pb(px(SpacingScale::S2))
                .text_color(t.text_subtle.hsla())
                .child(f)
        });

        let body_el = div()
            .w_full()
            .flex_1()
            .p(px(SpacingScale::S3))
            .bg(t.bg_default.hsla())
            .rounded(BorderRadius::Lg.px())
            .text_color(t.text_default.hsla())
            .flex()
            .flex_col()
            .gap(px(SpacingScale::S3))
            .children(self.body);

        let card = div()
            .w_full()
            .relative()
            .p(px(SpacingScale::S2))
            .rounded(BorderRadius::Xl.px())
            .border_1()
            .border_color(transparent_black())
            .bg(t.bg_strong.hsla())
            .text_size(TypeScale::S300.px())
            .text_color(t.text_default.hsla())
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
