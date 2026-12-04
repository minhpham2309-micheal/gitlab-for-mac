//! Pajamas `GlBarChart` (horizontal), `GlColumnChart` (vertical), and multi-series
//! `GlStackedColumnChart` (stacked & tiled + overlay line) built on `plot` scales + `canvas`.

use gpui_kit::{
    canvas,
    component::plot::scale::{Scale as _, ScaleBand, ScaleLinear},
    div, point, px, size, AnyElement, App, Bounds, Corners, Edges, ElementId, Hsla, PaintQuad,
    ParentElement as _, PathBuilder, Pixels, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::chart_base::{GlChart, GlChartLegend, GlChartLegendItem, SeriesSwatch};
use super::palette::DataVizPalette;

/// Single labeled bar/column value.
#[derive(Debug, Clone)]
pub struct GlBarDatum { pub label: SharedString, pub value: f32 }

impl GlBarDatum {
    pub fn new(label: impl Into<SharedString>, value: f32) -> Self { Self { label: label.into(), value } }
}

/// Multi-series bar stack specification.
#[derive(Debug, Clone)]
pub struct GlStackedSeries { pub name: SharedString, pub values: Vec<f32>, pub color_override: Option<Hsla> }

impl GlStackedSeries {
    pub fn new(name: impl Into<SharedString>, values: Vec<f32>) -> Self {
        Self { name: name.into(), values, color_override: None }
    }
    pub fn color(mut self, c: Hsla) -> Self { self.color_override = Some(c); self }
}

/// Grouping layout for [`GlStackedColumnChart`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlStackMode { #[default] Stacked, Tiled }

/// Compute per-category stacked positive totals across all series.
pub fn stacked_column_totals(categories_len: usize, series: &[GlStackedSeries]) -> Vec<f32> {
    let mut totals = vec![0.0_f32; categories_len];
    for s in series {
        for (ix, slot) in totals.iter_mut().enumerate() {
            *slot += s.values.get(ix).copied().unwrap_or(0.0).max(0.0);
        }
    }
    totals
}

fn fill_rect(bounds: Bounds<Pixels>, color: Hsla, radius: f32, window: &mut Window) {
    window.paint_quad(PaintQuad {
        bounds, corner_radii: Corners::all(px(radius)), background: color.into(),
        border_widths: Edges::default(), border_color: gpui_kit::transparent_black(),
        border_style: gpui_kit::BorderStyle::Solid,
    });
}

/// Pajamas horizontal bar chart with category & value labels.
pub struct GlBarChart { id: ElementId, title: Option<SharedString>, data: Vec<GlBarDatum> }

impl GlBarChart {
    pub fn new(id: impl Into<ElementId>, data: Vec<GlBarDatum>) -> Self { Self { id: id.into(), title: None, data } }
    pub fn title(mut self, t: impl Into<SharedString>) -> Self { self.title = Some(t.into()); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let mut frame = GlChart::new(self.id);
        if let Some(ttl) = self.title { frame = frame.title(ttl); }
        if self.data.is_empty() { return frame.empty_message("No bar data").render(cx); }
        let max_v = self.data.iter().map(|d| d.value.max(0.0)).fold(1.0_f32, f32::max);
        let fill = DataVizPalette::categorical(0, dark);

        let mut rows = div().w_full().flex().flex_col().gap(px(SpacingScale::S2));
        for d in self.data {
            let pct = (d.value.max(0.0) / max_v).clamp(0.0, 1.0);
            rows = rows.child(
                div().w_full().flex().items_center().gap(px(SpacingScale::S2))
                    .child(div().w(px(96.0)).truncate().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(d.label))
                    .child(div().flex_1().h(px(14.0)).rounded(px(3.0)).bg(t.bg_subtle.hsla()).overflow_hidden()
                        .child(div().h_full().w(gpui_kit::relative(pct)).bg(fill)))
                    .child(div().w(px(44.0)).text_size(TypeScale::S100.px()).text_color(t.text_default.hsla()).child(format!("{:.1}", d.value))),
            );
        }
        frame.body(rows).render(cx)
    }
}

/// Pajamas vertical column chart using `ScaleBand` + `ScaleLinear`.
pub struct GlColumnChart { id: ElementId, title: Option<SharedString>, data: Vec<GlBarDatum>, height_px: f32 }

impl GlColumnChart {
    pub fn new(id: impl Into<ElementId>, data: Vec<GlBarDatum>) -> Self { Self { id: id.into(), title: None, data, height_px: 160.0 } }
    pub fn title(mut self, t: impl Into<SharedString>) -> Self { self.title = Some(t.into()); self }
    pub fn height(mut self, h: f32) -> Self { self.height_px = h.max(60.0); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let cats: Vec<SharedString> = self.data.iter().map(|d| d.label.clone()).collect();
        let vals: Vec<f32> = self.data.iter().map(|d| d.value).collect();
        let mut chart = GlStackedColumnChart::new(self.id, cats, vec![GlStackedSeries::new("Value", vals)]).height(self.height_px);
        if let Some(ttl) = self.title { chart = chart.title(ttl); }
        chart.render(cx)
    }
}

/// Multi-series Pajamas stacked/tiled column chart with optional overlay line series.
pub struct GlStackedColumnChart {
    id: ElementId, title: Option<SharedString>, categories: Vec<SharedString>,
    series: Vec<GlStackedSeries>, overlay_line: Option<Vec<f32>>, mode: GlStackMode, height_px: f32,
}

impl GlStackedColumnChart {
    pub fn new(id: impl Into<ElementId>, categories: Vec<SharedString>, series: Vec<GlStackedSeries>) -> Self {
        Self { id: id.into(), title: None, categories, series, overlay_line: None, mode: GlStackMode::Stacked, height_px: 180.0 }
    }
    pub fn title(mut self, t: impl Into<SharedString>) -> Self { self.title = Some(t.into()); self }
    pub fn mode(mut self, m: GlStackMode) -> Self { self.mode = m; self }
    pub fn overlay_line(mut self, vals: Vec<f32>) -> Self { self.overlay_line = Some(vals); self }
    pub fn height(mut self, h: f32) -> Self { self.height_px = h.max(60.0); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let mut frame = GlChart::new(self.id.clone());
        if let Some(ttl) = self.title { frame = frame.title(ttl); }
        if self.categories.is_empty() || self.series.is_empty() { return frame.empty_message("No column data").render(cx); }

        let legend_items: Vec<GlChartLegendItem> = self.series.iter().enumerate().map(|(ix, s)| {
            let color = s.color_override.unwrap_or_else(|| DataVizPalette::categorical(ix, dark));
            GlChartLegendItem { label: s.name.clone(), color, swatch: SeriesSwatch::Bar, hidden: false, stats: None }
        }).collect();

        let max_y = match self.mode {
            GlStackMode::Stacked => stacked_column_totals(self.categories.len(), &self.series).into_iter().fold(1.0_f32, f32::max),
            GlStackMode::Tiled => self.series.iter().flat_map(|s| s.values.iter().copied()).fold(1.0_f32, f32::max),
        }.max(self.overlay_line.as_ref().map(|v| v.iter().copied().fold(0.0_f32, f32::max)).unwrap_or(0.0));

        let cats: Vec<usize> = (0..self.categories.len()).collect();
        let series_data: Vec<(Vec<f32>, Hsla)> = self.series.into_iter().enumerate()
            .map(|(ix, s)| (s.values, s.color_override.unwrap_or_else(|| DataVizPalette::categorical(ix, dark)))).collect();
        let mode = self.mode;
        let overlay = self.overlay_line;
        let overlay_col = DataVizPalette::categorical(series_data.len(), dark);

        let cnv = canvas(|_, _, _| (), move |b, _, window, _| {
            let (x0, y0) = (f32::from(b.origin.x) + 8.0, f32::from(b.origin.y) + 8.0);
            let (w, h) = ((f32::from(b.size.width) - 16.0).max(16.0), (f32::from(b.size.height) - 16.0).max(16.0));
            let sb = ScaleBand::new(cats.clone(), [x0, x0 + w]).padding_inner(0.25).padding_outer(0.15);
            let sy = ScaleLinear::new([0.0_f32, max_y], [y0 + h, y0]);
            let bw = sb.band_width().max(4.0);
            let base_y = y0 + h;

            for &ci in &cats {
                let Some(bx) = sb.tick(&ci) else { continue; };
                match mode {
                    GlStackMode::Stacked => {
                        let mut acc = 0.0_f32;
                        for (vals, col) in &series_data {
                            let v = vals.get(ci).copied().unwrap_or(0.0).max(0.0);
                            if v <= 0.0 { continue; }
                            let top = sy.tick(&(acc + v)).unwrap_or(base_y);
                            let bot = sy.tick(&acc).unwrap_or(base_y);
                            fill_rect(Bounds::new(point(px(bx), px(top)), size(px(bw), px((bot - top).max(1.0)))), *col, 2.0, window);
                            acc += v;
                        }
                    }
                    GlStackMode::Tiled => {
                        let sub_w = (bw / series_data.len().max(1) as f32).max(2.0);
                        for (si, (vals, col)) in series_data.iter().enumerate() {
                            let v = vals.get(ci).copied().unwrap_or(0.0).max(0.0);
                            let top = sy.tick(&v).unwrap_or(base_y);
                            fill_rect(Bounds::new(point(px(bx + sub_w * si as f32), px(top)), size(px((sub_w - 1.0).max(1.0)), px((base_y - top).max(1.0)))), *col, 2.0, window);
                        }
                    }
                }
            }

            if let Some(ov) = &overlay && ov.len() >= 2 {
                let mut pb = PathBuilder::stroke(px(2.0));
                let mut started = false;
                for &ci in &cats {
                    if let (Some(bx), Some(&v)) = (sb.tick(&ci), ov.get(ci)) && let Some(py_v) = sy.tick(&v) {
                        let p = point(px(bx + bw * 0.5), px(py_v));
                        if !started { pb.move_to(p); started = true; } else { pb.line_to(p); }
                    }
                }
                if let Ok(path) = pb.build() { window.paint_path(path, overlay_col); }
            }
        }).w_full().h(px(self.height_px));

        let mut axis = div().w_full().flex().items_center().justify_around();
        for cat in self.categories {
            axis = axis.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(cat));
        }
        frame.body(div().flex().flex_col().gap(px(SpacingScale::S1)).child(cnv).child(axis))
            .legend(GlChartLegend::new(ElementId::NamedChild(self.id.into(), "leg".into()), legend_items).render(cx))
            .render(cx)
    }
}
