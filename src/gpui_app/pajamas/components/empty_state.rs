//! Pajamas `GlEmptyState` (Full & Compact modes with pre-resolved Light/Dark `GlIllustration`).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    FontWeightToken, GlIllustration, GlIllustrationSize, LineHeightToken, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::button::{GlButton, GlButtonCategory, GlButtonVariant};
use super::child_id;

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
        let is_full = self.mode == GlEmptyStateMode::Full;
        let ill_size = if is_full { GlIllustrationSize::Md } else { GlIllustrationSize::Sm };
        let ill_el = self.illustration.map(|name| GlIllustration::new(name).size(ill_size).build(cx));

        let mut title_el = div()
            .text_size(if is_full { TypeScale::S800.px() } else { TypeScale::S400.px() })
            .line_height(if is_full { LineHeightToken::Lh36.px() } else { TypeScale::S400.line_height_px() })
            .font_weight(FontWeightToken::Bold.weight())
            .text_color(t.text_heading.hsla())
            .child(self.title);
        if is_full {
            title_el = title_el.text_center().mt(px(SpacingScale::S4));
        }

        let mut text_col = div().flex().flex_col().child(title_el);
        if is_full {
            text_col = text_col.items_center();
        }
        if let Some(desc) = self.description {
            let mut desc_el = div()
                .max_w(px(520.0))
                .mt(px(SpacingScale::S4))
                .text_size(TypeScale::S300.px())
                .line_height(TypeScale::S300.line_height_px())
                .text_color(t.text_subtle.hsla())
                .child(desc);
            if is_full {
                desc_el = desc_el.text_center();
            }
            text_col = text_col.child(desc_el);
        }
        if self.primary_action.is_some() || self.secondary_action.is_some() {
            let mut actions = div()
                .mt(px(if is_full { SpacingScale::S5 } else { SpacingScale::S4 }))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(SpacingScale::S3));
            if is_full {
                actions = actions.justify_center();
            }
            if let Some((label, cb)) = self.primary_action {
                actions = actions.child(
                    GlButton::new(child_id(&self.id, "pri")).label(label).variant(GlButtonVariant::Confirm)
                        .on_click(move |ev, w, cx| cb(ev, w, cx)).render(cx),
                );
            }
            if let Some((label, cb)) = self.secondary_action {
                actions = actions.child(
                    GlButton::new(child_id(&self.id, "sec")).label(label).category(GlButtonCategory::Secondary)
                        .on_click(move |ev, w, cx| cb(ev, w, cx)).render(cx),
                );
            }
            text_col = text_col.child(actions);
        }

        let root = match self.mode {
            GlEmptyStateMode::Full => div()
                .id(self.id).w_full().py(px(SpacingScale::S7)).px(px(SpacingScale::S5))
                .flex().flex_col().items_center().justify_center(),
            GlEmptyStateMode::Compact => div()
                .id(self.id).w_full().p(px(SpacingScale::S5))
                .flex().flex_row().items_center().justify_center().gap(px(SpacingScale::S5)),
        };
        root.children(ill_el).child(text_col).into_any_element()
    }
}
