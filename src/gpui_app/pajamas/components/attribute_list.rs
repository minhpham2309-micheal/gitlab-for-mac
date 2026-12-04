//! Pajamas `GlAttributeList` responsive horizontal/vertical key-value layout.

use gpui_kit::{
    div, px, AnyElement, App, IntoElement as _, ParentElement as _, SharedString, Styled as _,
};

use crate::gpui_app::pajamas::foundations::{
    FontWeightToken, GlIcon, GlIconSize, GlIconVariant, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlAttributeLayout { #[default] Horizontal, Vertical }

/// One key-value entry inside [`GlAttributeList`].
#[derive(Debug, Clone)]
pub struct GlAttributeItem {
    pub label: SharedString,
    pub value: SharedString,
    pub icon: Option<SharedString>,
}

impl GlAttributeItem {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self { label: label.into(), value: value.into(), icon: None }
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self { self.icon = Some(icon.into()); self }
}

/// Pajamas attribute list pairing icon + bold label + description value.
#[derive(Debug, Clone)]
pub struct GlAttributeList {
    items: Vec<GlAttributeItem>,
    layout: GlAttributeLayout,
    label_width_px: f32,
}

impl GlAttributeList {
    pub fn new(items: Vec<GlAttributeItem>) -> Self {
        Self { items, layout: GlAttributeLayout::Horizontal, label_width_px: 160.0 }
    }

    pub fn layout(mut self, layout: GlAttributeLayout) -> Self { self.layout = layout; self }
    pub fn label_width(mut self, width_px: f32) -> Self { self.label_width_px = width_px.max(80.0); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut list = div().w_full().flex().flex_col().gap(px(SpacingScale::S3));
        for item in self.items {
            let mut label_row = div()
                .flex()
                .items_center()
                .gap(px(SpacingScale::S2))
                .text_size(TypeScale::S300.px())
                .font_weight(FontWeightToken::Semibold.weight())
                .text_color(t.text_default.hsla());
            if self.layout == GlAttributeLayout::Horizontal {
                label_row = label_row.w(px(self.label_width_px)).flex_shrink_0();
            }
            if let Some(icon) = item.icon {
                label_row = label_row.child(
                    GlIcon::new(icon).size(GlIconSize::Px16).variant(GlIconVariant::Subtle).build(cx),
                );
            }
            label_row = label_row.child(item.label);

            let val_el = div()
                .flex_1()
                .min_w_0()
                .text_size(TypeScale::S300.px())
                .text_color(t.text_subtle.hsla())
                .child(item.value);

            let row = match self.layout {
                GlAttributeLayout::Horizontal => div().w_full().flex().flex_row().items_start().gap(px(SpacingScale::S4)),
                GlAttributeLayout::Vertical => div().w_full().flex().flex_col().gap(px(SpacingScale::S1)),
            };
            list = list.child(row.child(label_row).child(val_el));
        }
        list.into_any_element()
    }
}
