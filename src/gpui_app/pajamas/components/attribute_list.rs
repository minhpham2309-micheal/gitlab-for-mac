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

/// Pajamas attribute list pairing icon + label (`text_strong 400`) + value (`text_default`).
#[derive(Debug, Clone)]
pub struct GlAttributeList {
    items: Vec<GlAttributeItem>,
    layout: GlAttributeLayout,
    label_width_px: f32,
    columns: u8,
}

impl GlAttributeList {
    pub fn new(items: Vec<GlAttributeItem>) -> Self {
        Self { items, layout: GlAttributeLayout::Horizontal, label_width_px: 160.0, columns: 1 }
    }

    pub fn layout(mut self, layout: GlAttributeLayout) -> Self { self.layout = layout; self }
    pub fn label_width(mut self, width_px: f32) -> Self { self.label_width_px = width_px.max(80.0); self }
    pub fn columns(mut self, columns: u8) -> Self { self.columns = columns.clamp(1, 2); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let render_item = |item: GlAttributeItem| {
            let mut label_row = div()
                .flex()
                .items_center()
                .gap(px(SpacingScale::S3))
                .text_size(TypeScale::S300.px())
                .font_weight(FontWeightToken::Normal.weight())
                .text_color(t.text_strong.hsla());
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
                .text_color(t.text_default.hsla())
                .child(item.value);

            let row = match self.layout {
                GlAttributeLayout::Horizontal => div().w_full().flex().flex_row().items_start().gap(px(SpacingScale::S4)),
                GlAttributeLayout::Vertical => div().w_full().flex().flex_col().gap(px(SpacingScale::S2)),
            };
            row.py(px(SpacingScale::S5))
                .border_b_1()
                .border_color(t.border_default.hsla())
                .child(label_row)
                .child(val_el)
        };

        if self.columns == 2 && self.items.len() > 1 {
            let mid = self.items.len().div_ceil(2);
            let mut left = div().flex_1().min_w_0().flex().flex_col();
            let mut right = div().flex_1().min_w_0().flex().flex_col();
            for (ix, item) in self.items.into_iter().enumerate() {
                if ix < mid {
                    left = left.child(render_item(item));
                } else {
                    right = right.child(render_item(item));
                }
            }
            return div()
                .w_full()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(SpacingScale::S7))
                .child(left)
                .child(right)
                .into_any_element();
        }

        let mut list = div().w_full().flex().flex_col();
        for item in self.items {
            list = list.child(render_item(item));
        }
        list.into_any_element()
    }
}
