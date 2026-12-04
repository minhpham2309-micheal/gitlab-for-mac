//! Pajamas `GlSingleStat` metric display powered by `GlAnimatedNumber` and semantic `GlBadge`.

use gpui_kit::{
    div, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{GlBadge, GlBadgeVariant};
use crate::gpui_app::pajamas::foundations::{
    FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;
use crate::gpui_app::pajamas::utilities::GlAnimatedNumber;

/// Pajamas KPI single-stat metric card (title, animated number, unit, meta badge/icon).
pub struct GlSingleStat {
    id: ElementId,
    title: SharedString,
    value: f64,
    decimal_places: usize,
    unit: Option<SharedString>,
    title_icon: Option<SharedString>,
    meta_text: Option<SharedString>,
    meta_icon: Option<SharedString>,
    variant: GlBadgeVariant,
    reduce_motion_override: Option<bool>,
}

impl GlSingleStat {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, value: f64) -> Self {
        Self {
            id: id.into(), title: title.into(), value, decimal_places: 0, unit: None,
            title_icon: None, meta_text: None, meta_icon: None, variant: GlBadgeVariant::Neutral,
            reduce_motion_override: None,
        }
    }
    pub fn decimal_places(mut self, d: usize) -> Self { self.decimal_places = d; self }
    pub fn unit(mut self, u: impl Into<SharedString>) -> Self { self.unit = Some(u.into()); self }
    pub fn title_icon(mut self, ic: impl Into<SharedString>) -> Self { self.title_icon = Some(ic.into()); self }
    pub fn meta(mut self, text: impl Into<SharedString>, variant: GlBadgeVariant) -> Self {
        self.meta_text = Some(text.into()); self.variant = variant; self
    }
    pub fn meta_icon(mut self, ic: impl Into<SharedString>) -> Self { self.meta_icon = Some(ic.into()); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self { self.reduce_motion_override = r; self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let mut title_row = div().flex().items_center().gap(px(SpacingScale::S2));
        if let Some(ic) = self.title_icon {
            title_row = title_row.child(GlIcon::new(ic).size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx));
        }
        title_row = title_row.child(
            div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Semibold.weight())
                .text_color(t.text_subtle.hsla()).child(self.title),
        );

        let num = GlAnimatedNumber::new(ElementId::NamedChild(self.id.clone().into(), "num".into()), self.value)
            .decimal_places(self.decimal_places)
            .reduce_motion_override(self.reduce_motion_override)
            .render(window, cx);

        let mut val_row = div().flex().items_baseline().gap(px(SpacingScale::S1))
            .child(div().text_size(TypeScale::S800.px()).font_weight(FontWeightToken::Bold.weight())
                .text_color(t.text_heading.hsla()).child(num));
        if let Some(u) = self.unit {
            val_row = val_row.child(div().text_size(TypeScale::S400.px()).text_color(t.text_subtle.hsla()).child(u));
        }

        let mut wrap = div().id(self.id.clone()).flex().flex_col().gap(px(SpacingScale::S1))
            .child(title_row).child(val_row);

        if let Some(meta) = self.meta_text {
            let mut b = GlBadge::new(ElementId::NamedChild(self.id.into(), "meta".into()))
                .label(meta).variant(self.variant);
            if let Some(ic) = self.meta_icon { b = b.icon(ic); }
            wrap = wrap.child(div().pt(px(SpacingScale::S1)).child(b.render(cx)));
        }
        wrap.into_any_element()
    }
}
