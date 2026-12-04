//! Shared chart primitives: `GlChart`, `GlChartLegend`, `GlChartSeriesLabel`, and `GlChartTooltip`.

use std::rc::Rc;

use gpui_kit::{
    div, prelude::FluentBuilder as _, px, AnyElement, App, ElementId, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::GlSkeletonLoader;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type ToggleSeriesCb = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Stroke style for line & overlay series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SeriesStroke { #[default] Solid, Dashed }

/// Visual swatch rendered by [`GlChartSeriesLabel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeriesSwatch { Line(SeriesStroke), Bar, Dot }

/// Summary metrics displayed in tabular [`GlChartLegend`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartSeriesStats { pub min: f32, pub max: f32, pub avg: f32, pub current: f32 }

/// Compute `(min, max, avg, current)` summary stats for a data series.
pub fn compute_series_stats(values: &[f32]) -> Option<ChartSeriesStats> {
    if values.is_empty() { return None; }
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    let mut sum = 0.0_f64;
    for &v in values {
        if v < min { min = v; }
        if v > max { max = v; }
        sum += f64::from(v);
    }
    Some(ChartSeriesStats { min, max, avg: (sum / values.len() as f64) as f32, current: *values.last().unwrap() })
}

/// Pajamas `GlChartSeriesLabel` swatch + series name.
pub struct GlChartSeriesLabel { label: SharedString, color: Hsla, swatch: SeriesSwatch, muted: bool }

impl GlChartSeriesLabel {
    pub fn new(label: impl Into<SharedString>, color: Hsla) -> Self {
        Self { label: label.into(), color, swatch: SeriesSwatch::Line(SeriesStroke::Solid), muted: false }
    }
    pub fn swatch(mut self, s: SeriesSwatch) -> Self { self.swatch = s; self }
    pub fn muted(mut self, m: bool) -> Self { self.muted = m; self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mark: AnyElement = match self.swatch {
            SeriesSwatch::Line(SeriesStroke::Solid) => div().w(px(14.0)).h(px(3.0)).rounded(BorderRadius::Full.px()).bg(self.color).into_any_element(),
            SeriesSwatch::Line(SeriesStroke::Dashed) => div().w(px(14.0)).flex().items_center().gap(px(2.0))
                .child(div().w(px(5.0)).h(px(2.0)).bg(self.color))
                .child(div().w(px(5.0)).h(px(2.0)).bg(self.color))
                .into_any_element(),
            SeriesSwatch::Bar => div().w(px(10.0)).h(px(10.0)).rounded(BorderRadius::Xs.px()).bg(self.color).into_any_element(),
            SeriesSwatch::Dot => div().w(px(8.0)).h(px(8.0)).rounded(BorderRadius::Full.px()).bg(self.color).into_any_element(),
        };
        div()
            .flex().items_center().gap(px(SpacingScale::S2))
            .when(self.muted, |d| d.opacity(0.45))
            .child(mark)
            .child(div().text_size(TypeScale::S100.px()).text_color(t.text_default.hsla()).child(self.label))
            .into_any_element()
    }
}

#[derive(Debug, Clone)]
pub struct GlChartLegendItem {
    pub label: SharedString, pub color: Hsla, pub swatch: SeriesSwatch, pub hidden: bool, pub stats: Option<ChartSeriesStats>,
}

/// Interactive Pajamas chart legend (inline or tabular with min/max/avg/current).
pub struct GlChartLegend { id: ElementId, items: Vec<GlChartLegendItem>, tabular: bool, on_toggle: Option<ToggleSeriesCb> }

impl GlChartLegend {
    pub fn new(id: impl Into<ElementId>, items: Vec<GlChartLegendItem>) -> Self {
        Self { id: id.into(), items, tabular: false, on_toggle: None }
    }
    pub fn tabular(mut self, t: bool) -> Self { self.tabular = t; self }
    pub fn on_toggle(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut wrap = if self.tabular {
            div().id(self.id.clone()).w_full().flex().flex_col().gap(px(SpacingScale::S1))
        } else {
            div().id(self.id.clone()).w_full().flex().items_center().flex_wrap().gap(px(SpacingScale::S3))
        };
        for (ix, item) in self.items.into_iter().enumerate() {
            let lid = ElementId::NamedChild(self.id.clone().into(), format!("lg-{ix}").into());
            let mut row = div()
                .id(lid).px(px(SpacingScale::S1)).py(px(2.0)).rounded(BorderRadius::Sm.px())
                .flex().items_center().justify_between().gap(px(SpacingScale::S3)).cursor_pointer()
                .hover(move |s| s.bg(t.bg_subtle.hsla()))
                .child(GlChartSeriesLabel::new(item.label, item.color).swatch(item.swatch).muted(item.hidden).render(cx));
            if self.tabular && let Some(st) = item.stats {
                row = row.child(
                    div().flex().items_center().gap(px(SpacingScale::S3))
                        .text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla())
                        .child(format!("Min {:.1}", st.min)).child(format!("Avg {:.1}", st.avg))
                        .child(format!("Max {:.1}", st.max)).child(format!("Cur {:.1}", st.current)),
                );
            }
            if let Some(cb) = self.on_toggle.clone() { row = row.on_click(move |_, w, cx| cb(ix, w, cx)); }
            wrap = wrap.child(row);
        }
        wrap.into_any_element()
    }
}

/// Single hovered series row inside [`GlChartTooltip`].
#[derive(Debug, Clone)]
pub struct GlChartTooltipRow { pub label: SharedString, pub value: SharedString, pub color: Hsla }

/// Pajamas chart hover tooltip (`max-width: 512px`).
pub struct GlChartTooltip { pub title: SharedString, pub rows: Vec<GlChartTooltipRow> }

impl GlChartTooltip {
    pub fn new(title: impl Into<SharedString>, rows: Vec<GlChartTooltipRow>) -> Self {
        Self { title: title.into(), rows }
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let mut card = div()
            .max_w(px(512.0)).p(px(SpacingScale::S3)).rounded(BorderRadius::Md.px())
            .bg(t.bg_overlap.hsla()).border_1().border_color(t.border_default.hsla())
            .shadow(ShadowLevel::Md.box_shadows(dark)).flex().flex_col().gap(px(SpacingScale::S1))
            .child(div().text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Semibold.weight())
                .text_color(t.text_heading.hsla()).child(self.title));
        for row in self.rows {
            card = card.child(
                div().flex().items_center().justify_between().gap(px(SpacingScale::S4))
                    .child(GlChartSeriesLabel::new(row.label, row.color).swatch(SeriesSwatch::Dot).render(cx))
                    .child(div().text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Semibold.weight())
                        .text_color(t.text_default.hsla()).child(row.value)),
            );
        }
        card.into_any_element()
    }
}

/// Shared Pajamas `GlChart` container handling title, loading skeleton, empty state, canvas & legend.
pub struct GlChart {
    id: ElementId, title: Option<SharedString>, loading: bool, empty_message: Option<SharedString>,
    body: Option<AnyElement>, legend: Option<AnyElement>,
}

impl GlChart {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), title: None, loading: false, empty_message: None, body: None, legend: None }
    }
    pub fn title(mut self, t: impl Into<SharedString>) -> Self { self.title = Some(t.into()); self }
    pub fn loading(mut self, l: bool) -> Self { self.loading = l; self }
    pub fn empty_message(mut self, msg: impl Into<SharedString>) -> Self { self.empty_message = Some(msg.into()); self }
    pub fn body(mut self, el: impl IntoElement) -> Self { self.body = Some(el.into_any_element()); self }
    pub fn legend(mut self, el: impl IntoElement) -> Self { self.legend = Some(el.into_any_element()); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut wrap = div().id(self.id.clone()).w_full().flex().flex_col().gap(px(SpacingScale::S2));
        if let Some(title) = self.title {
            wrap = wrap.child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight())
                .text_color(t.text_heading.hsla()).child(title));
        }
        if self.loading {
            return wrap.child(GlSkeletonLoader::new(ElementId::NamedChild(self.id.into(), "sk".into())).lines(4).render(cx))
                .into_any_element();
        }
        if let Some(msg) = self.empty_message {
            return wrap.child(
                div().w_full().py(px(SpacingScale::S5)).flex().items_center().justify_center()
                    .text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(msg),
            ).into_any_element();
        }
        if let Some(body) = self.body { wrap = wrap.child(body); }
        if let Some(legend) = self.legend { wrap = wrap.child(legend); }
        wrap.into_any_element()
    }
}
