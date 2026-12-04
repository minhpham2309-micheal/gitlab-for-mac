//! Pajamas `GlDiscreteScatterChart` (symbol shapes on `plot` scales) & `GlHeatmap` (sequential ramp).

use gpui_kit::{
    canvas,
    component::plot::scale::{Scale as _, ScaleLinear},
    div, point, px, size, AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement as _,
    ParentElement as _, PathBuilder, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window,
};

use crate::gpui_app::pajamas::components::GlTooltip;
use crate::gpui_app::pajamas::foundations::{BorderRadius, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::chart_base::{GlChart, GlChartLegend, GlChartLegendItem, SeriesSwatch};
use super::palette::{DataVizHue, DataVizPalette};

type ScatterSeriesPaint = (Vec<(f32, f32)>, ScatterSymbol, Hsla);

/// Point symbol shapes for [`GlDiscreteScatterChart`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ScatterSymbol { #[default] Circle, Square, Diamond }

/// Single datum point inside [`GlScatterSeries`].
#[derive(Debug, Clone)]
pub struct GlScatterPoint { pub x: f32, pub y: f32, pub label: Option<SharedString> }

/// One series in [`GlDiscreteScatterChart`].
#[derive(Debug, Clone)]
pub struct GlScatterSeries {
    pub name: SharedString,
    pub points: Vec<GlScatterPoint>,
    pub symbol: ScatterSymbol,
    pub color_override: Option<Hsla>,
}

impl GlScatterSeries {
    pub fn new(name: impl Into<SharedString>, points: Vec<GlScatterPoint>) -> Self {
        Self { name: name.into(), points, symbol: ScatterSymbol::Circle, color_override: None }
    }
    pub fn symbol(mut self, s: ScatterSymbol) -> Self { self.symbol = s; self }
    pub fn color(mut self, c: Hsla) -> Self { self.color_override = Some(c); self }
}

/// Pajamas discrete scatter chart painting distinct symbol shapes across series.
pub struct GlDiscreteScatterChart {
    id: ElementId,
    title: Option<SharedString>,
    series: Vec<GlScatterSeries>,
    height_px: f32,
}

impl GlDiscreteScatterChart {
    pub fn new(id: impl Into<ElementId>, series: Vec<GlScatterSeries>) -> Self {
        Self { id: id.into(), title: None, series, height_px: 180.0 }
    }
    pub fn title(mut self, t: impl Into<SharedString>) -> Self { self.title = Some(t.into()); self }
    pub fn height(mut self, h: f32) -> Self { self.height_px = h.max(60.0); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let grid_col = cx.pajamas().border_subtle.hsla();
        let mut frame = GlChart::new(self.id.clone());
        if let Some(ttl) = self.title { frame = frame.title(ttl); }
        let has_pts = self.series.iter().any(|s| !s.points.is_empty());
        if !has_pts { return frame.empty_message("No scatter points").render(cx); }

        let legend: Vec<GlChartLegendItem> = self.series.iter().enumerate().map(|(ix, s)| {
            GlChartLegendItem {
                label: s.name.clone(),
                color: s.color_override.unwrap_or_else(|| DataVizPalette::categorical(ix, dark)),
                swatch: SeriesSwatch::Dot, hidden: false, stats: None,
            }
        }).collect();

        let data: Vec<ScatterSeriesPaint> = self.series.into_iter().enumerate().map(|(ix, s)| {
            let col = s.color_override.unwrap_or_else(|| DataVizPalette::categorical(ix, dark));
            (s.points.into_iter().map(|p| (p.x, p.y)).collect(), s.symbol, col)
        }).collect();

        let cnv = canvas(|_, _, _| (), move |b, _, w, _| paint_scatter(b, &data, grid_col, w))
            .w_full().h(px(self.height_px));

        frame.body(cnv).legend(GlChartLegend::new(ElementId::NamedChild(self.id.into(), "leg".into()), legend).render(cx)).render(cx)
    }
}

fn paint_scatter(
    bounds: Bounds<gpui_kit::Pixels>,
    data: &[ScatterSeriesPaint],
    grid_col: Hsla,
    window: &mut Window,
) {
    let (x0, y0) = (f32::from(bounds.origin.x) + 12.0, f32::from(bounds.origin.y) + 10.0);
    let (w, h) = ((f32::from(bounds.size.width) - 24.0).max(16.0), (f32::from(bounds.size.height) - 20.0).max(16.0));
    let (mut xmin, mut xmax, mut ymin, mut ymax) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
    for (pts, _, _) in data {
        for &(x, y) in pts { xmin = xmin.min(x); xmax = xmax.max(x); ymin = ymin.min(y); ymax = ymax.max(y); }
    }
    if (xmax - xmin).abs() < f32::EPSILON { xmax = xmin + 1.0; }
    if (ymax - ymin).abs() < f32::EPSILON { ymax = ymin + 1.0; }
    let sx = ScaleLinear::new([xmin, xmax], [x0, x0 + w]);
    let sy = ScaleLinear::new([ymin, ymax], [y0 + h, y0]);

    for g in 0..=3 {
        let gy = y0 + h * (g as f32 / 3.0);
        let mut pb = PathBuilder::stroke(px(1.0));
        pb.move_to(point(px(x0), px(gy))); pb.line_to(point(px(x0 + w), px(gy)));
        if let Ok(p) = pb.build() { window.paint_path(p, grid_col); }
    }

    for (pts, sym, col) in data {
        for (x, y) in pts {
            let (Some(cx_p), Some(cy_p)) = (sx.tick(x), sy.tick(y)) else { continue; };
            let r = 4.0_f32;
            let mut pb = PathBuilder::fill();
            match sym {
                ScatterSymbol::Diamond => {
                    pb.move_to(point(px(cx_p), px(cy_p - r)));
                    pb.line_to(point(px(cx_p + r), px(cy_p)));
                    pb.line_to(point(px(cx_p), px(cy_p + r)));
                    pb.line_to(point(px(cx_p - r), px(cy_p)));
                    pb.close();
                }
                ScatterSymbol::Square | ScatterSymbol::Circle => {
                    pb.move_to(point(px(cx_p - r), px(cy_p - r)));
                    pb.line_to(point(px(cx_p + r), px(cy_p - r)));
                    pb.line_to(point(px(cx_p + r), px(cy_p + r)));
                    pb.line_to(point(px(cx_p - r), px(cy_p + r)));
                    pb.close();
                }
            }
            if let Ok(p) = pb.build() { window.paint_path(p, *col); }
            let _ = size(px(r), px(r));
        }
    }
}

/// Normalize a heatmap cell value into `[0.0, 1.0]` for sequential ramp lookup.
pub fn heatmap_bin_fraction(value: f32, min: f32, max: f32) -> f32 {
    let span = max - min;
    if span <= f32::EPSILON { return 0.5; }
    ((value - min) / span).clamp(0.0, 1.0)
}

/// Pajamas 2D matrix heatmap using the compiled `data-viz` sequential color ramp.
pub struct GlHeatmap {
    id: ElementId,
    title: Option<SharedString>,
    row_labels: Vec<SharedString>,
    col_labels: Vec<SharedString>,
    matrix: Vec<Vec<f32>>,
    hue: DataVizHue,
}

impl GlHeatmap {
    pub fn new(id: impl Into<ElementId>, row_labels: Vec<SharedString>, col_labels: Vec<SharedString>, matrix: Vec<Vec<f32>>) -> Self {
        Self { id: id.into(), title: None, row_labels, col_labels, matrix, hue: DataVizHue::Blue }
    }
    pub fn title(mut self, t: impl Into<SharedString>) -> Self { self.title = Some(t.into()); self }
    pub fn hue(mut self, h: DataVizHue) -> Self { self.hue = h; self }

    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let mut frame = GlChart::new(self.id.clone());
        if let Some(ttl) = self.title { frame = frame.title(ttl); }
        let (mut min_v, mut max_v) = (f32::INFINITY, f32::NEG_INFINITY);
        for row in &self.matrix { for &v in row { min_v = min_v.min(v); max_v = max_v.max(v); } }
        if !min_v.is_finite() { return frame.empty_message("No heatmap data").render(cx); }

        let mut grid = div().w_full().flex().flex_col().gap(px(2.0));
        for (rix, row) in self.matrix.iter().enumerate() {
            let rlbl = self.row_labels.get(rix).cloned().unwrap_or_default();
            let mut tr = div().flex().items_center().gap(px(2.0))
                .child(div().w(px(64.0)).truncate().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(rlbl.clone()));
            for (cix, &val) in row.iter().enumerate() {
                let frac = heatmap_bin_fraction(val, min_v, max_v);
                let bg = DataVizPalette::sequential(self.hue, frac, dark);
                let clbl = self.col_labels.get(cix).cloned().unwrap_or_default();
                let tip = format!("{rlbl} / {clbl}: {val:.1}");
                let cid = ElementId::NamedChild(self.id.clone().into(), format!("hm-{rix}-{cix}").into());
                tr = tr.child(
                    div().id(cid).flex_1().h(px(22.0)).rounded(BorderRadius::Xs.px()).bg(bg)
                        .border_1().border_color(gpui_kit::transparent_black())
                        .hover(move |s| s.border_color(t.focus_ring_outer.hsla()))
                        .tooltip(move |w, cx| GlTooltip::new(tip.clone()).build(w, cx)),
                );
            }
            grid = grid.child(tr);
        }
        let mut foot = div().flex().items_center().gap(px(2.0)).pl(px(66.0));
        for col in self.col_labels {
            foot = foot.child(div().flex_1().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(col));
        }
        frame.body(grid.child(foot)).render(cx)
    }
}
