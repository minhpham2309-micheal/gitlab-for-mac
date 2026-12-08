//! Pajamas `GlBanner` (`[on-hold]` status on `design.gitlab.com`, implemented completely)
//! with `Promote` / `Introduce` variants, `GlIllustration` slot, and dismissible action.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIllustration, GlIllustrationSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _, PajamasTokens,
};

use super::button::{GlButton, GlButtonSize, GlButtonVariant};
use super::{button_extras::GlCloseButton, child_id};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlBannerVariant { #[default] Promote, Introduce }

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas promotional or feature-introduction banner card.
#[derive(Clone)]
pub struct GlBanner {
    id: ElementId,
    title: SharedString,
    body: SharedString,
    button_text: SharedString,
    illustration: Option<SharedString>,
    variant: GlBannerVariant,
    visible: bool,
    on_primary: Option<ClickCb>,
    on_close: Option<ClickCb>,
}

impl GlBanner {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        body: impl Into<SharedString>,
        button_text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            body: body.into(),
            button_text: button_text.into(),
            illustration: None,
            variant: GlBannerVariant::Promote,
            visible: true,
            on_primary: None,
            on_close: None,
        }
    }

    pub fn illustration(mut self, name: impl Into<SharedString>) -> Self { self.illustration = Some(name.into()); self }
    pub fn variant(mut self, variant: GlBannerVariant) -> Self { self.variant = variant; self }
    pub fn visible(mut self, visible: bool) -> Self { self.visible = visible; self }
    pub fn on_primary(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_primary = Some(Rc::new(f));
        self
    }
    pub fn on_close(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        if !self.visible {
            return div().into_any_element();
        }
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let (bg, border) = match self.variant {
            GlBannerVariant::Promote => (
                require_token_color(token_keys::BANNER_PROMO_BACKGROUND_COLOR, dark),
                require_token_color(token_keys::BANNER_PROMO_BORDER_COLOR, dark),
            ),
            GlBannerVariant::Introduce => (
                require_token_color(token_keys::FEEDBACK_INFO_BACKGROUND_COLOR, dark),
                require_token_color(token_keys::BANNER_INTRO_BORDER_COLOR, dark),
            ),
        };

        let ill_el = self.illustration.map(|name| {
            GlIllustration::new(name).size(GlIllustrationSize::Custom(120)).build(cx)
        });
        let mut cta = GlButton::new(child_id(&self.id, "cta"))
            .label(self.button_text)
            .variant(GlButtonVariant::Confirm)
            .size(GlButtonSize::Medium);
        if let Some(cb) = self.on_primary {
            cta = cta.on_click(move |ev, w, cx| cb(ev, w, cx));
        }

        let mut close_btn = GlCloseButton::new(child_id(&self.id, "close"));
        if let Some(cb) = self.on_close {
            close_btn = close_btn.on_click(move |ev, w, cx| cb(ev, w, cx));
        }

        div()
            .id(self.id)
            .relative()
            .w_full()
            .py(px(SpacingScale::S6))
            .pl(px(SpacingScale::S6))
            .pr(px(40.0))
            .rounded(BorderRadius::Lg.px())
            .border_1()
            .border_color(border)
            .bg(bg)
            .flex()
            .items_start()
            .gap(px(SpacingScale::S6))
            .children(ill_el)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(SpacingScale::S3))
                    .child(
                        div()
                            .text_size(TypeScale::S500.px())
                            .line_height(TypeScale::S500.line_height_px())
                            .font_weight(FontWeightToken::Bold.weight())
                            .text_color(t.text_heading.hsla())
                            .child(self.title),
                    )
                    .child(div().text_size(TypeScale::S300.px()).text_color(t.text_default.hsla()).child(self.body))
                    .child(div().pt(px(SpacingScale::S2)).child(cta.render(cx))),
            )
            .child(
                div()
                    .absolute()
                    .top(px(SpacingScale::S3))
                    .right(px(SpacingScale::S3))
                    .child(close_btn.render(cx)),
            )
            .into_any_element()
    }
}
