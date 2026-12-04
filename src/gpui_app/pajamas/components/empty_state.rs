//! Pajamas `GlEmptyState` (Full & Compact modes with pre-resolved Light/Dark `GlIllustration`).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    FontWeightToken, GlIllustration, GlIllustrationSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::button::{GlButton, GlButtonCategory, GlButtonVariant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlEmptyStateMode { #[default] Full, Compact }

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas empty state layout pairing Light/Dark multi-color illustration, copy, and CTAs.
#[derive(Clone)]
pub struct GlEmptyState {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    illustration: Option<SharedString>,
    mode: GlEmptyStateMode,
    primary_action: Option<(SharedString, ClickCb)>,
    secondary_action: Option<(SharedString, ClickCb)>,
}

impl GlEmptyState {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            illustration: None,
            mode: GlEmptyStateMode::Full,
            primary_action: None,
            secondary_action: None,
        }
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self { self.description = Some(desc.into()); self }
    pub fn illustration(mut self, name: impl Into<SharedString>) -> Self { self.illustration = Some(name.into()); self }
    pub fn mode(mut self, mode: GlEmptyStateMode) -> Self { self.mode = mode; self }
    pub fn primary_action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primary_action = Some((label.into(), Rc::new(f)));
        self
    }
    pub fn secondary_action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.secondary_action = Some((label.into(), Rc::new(f)));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let ill_size = match self.mode {
            GlEmptyStateMode::Full => GlIllustrationSize::Md,
            GlEmptyStateMode::Compact => GlIllustrationSize::Sm,
        };
        let ill_el = self.illustration.map(|name| GlIllustration::new(name).size(ill_size).build(cx));

        let mut text_col = div().flex().flex_col().gap(px(SpacingScale::S2)).child(
            div()
                .text_size(if self.mode == GlEmptyStateMode::Full { TypeScale::S600.px() } else { TypeScale::S400.px() })
                .font_weight(FontWeightToken::Semibold.weight())
                .text_color(t.text_heading.hsla())
                .child(self.title),
        );
        if self.mode == GlEmptyStateMode::Full {
            text_col = text_col.items_center();
        }
        if let Some(desc) = self.description {
            text_col = text_col.child(
                div().max_w(px(520.0)).text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).child(desc),
            );
        }
        if self.primary_action.is_some() || self.secondary_action.is_some() {
            let mut actions = div().pt(px(SpacingScale::S3)).flex().items_center().gap(px(SpacingScale::S3));
            if let Some((label, cb)) = self.primary_action {
                let pid = ElementId::NamedChild(self.id.clone().into(), "pri".into());
                actions = actions.child(
                    GlButton::new(pid).label(label).variant(GlButtonVariant::Confirm)
                        .on_click(move |ev, w, cx| cb(ev, w, cx)).render(cx),
                );
            }
            if let Some((label, cb)) = self.secondary_action {
                let sid = ElementId::NamedChild(self.id.clone().into(), "sec".into());
                actions = actions.child(
                    GlButton::new(sid).label(label).category(GlButtonCategory::Secondary)
                        .on_click(move |ev, w, cx| cb(ev, w, cx)).render(cx),
                );
            }
            text_col = text_col.child(actions);
        }

        let root = match self.mode {
            GlEmptyStateMode::Full => div()
                .id(self.id).w_full().py(px(SpacingScale::S7)).px(px(SpacingScale::S5))
                .flex().flex_col().items_center().justify_center().gap(px(SpacingScale::S4)),
            GlEmptyStateMode::Compact => div()
                .id(self.id).w_full().p(px(SpacingScale::S5))
                .flex().flex_row().items_center().justify_center().gap(px(SpacingScale::S5)),
        };
        root.children(ill_el).child(text_col).into_any_element()
    }
}
