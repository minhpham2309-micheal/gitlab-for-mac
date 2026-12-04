//! Multi-series `GlLineChart` (solid & dashed), `GlAreaChart`, and `GlSparklineChart`
//! built directly on `gpui_kit::component::plot::scale::ScaleLinear` + `PathBuilder`.

use gpui_kit::{
    canvas,
    component::plot::scale::{Scale as _, ScaleLinear},
    div, point, px, AnyElement, App, Bounds, ElementId, Hsla, IntoElement as _, ParentElement as _,
    PathBuilder, Pixels, Point, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::chart_base::{
    compute_series_stats, GlChart, GlChartLegend, GlChartLegendItem, SeriesStroke, SeriesSwatch,
};
use super::palette::DataVizPalette;

type LineSeriesPaint = (Vec<(f32, f32)>, SeriesStroke, Hsla);

/// Single plotted series in [`GlLineChart`] or [`GlAreaChart`].
#[derive(Debug, Clone)]
pub struct GlLineSeries {
    pub name: SharedString, pub points: Vec<(f32, f32)>, pub stroke: SeriesStroke,
    pub color_override: Option<Hsla>, pub hidden: bool,
}

impl GlLineSeries {
    pub fn new(name: impl Into<SharedString>, points: Vec<(f32, f32)>) -> Self {
        Self { name: name.into(), points, stroke: SeriesStroke::Solid, color_override: None, hidden: false }
    }
    pub fn dashed(mut self) -> Self { self.stroke = SeriesStroke::Dashed; self }
    pub fn color(mut self, c: Hsla) -> Self { self.color_override = Some(c); self }
    pub fn hidden(mut self, h: bool) -> Self { self.hidden = h; self }
}

/// Split a polyline into `(start, end)` dash segments of `dash_px` on / `gap_px` off.
pub fn dashed_segments(pts: &[Point<Pixels>], dash_px: f32, gap_px: f32) -> Vec<(Point<Pixels>, Point<Pixels>)> {
    if pts.len() < 2 { return Vec::new(); }
    let (dash, gap) = (dash_px.max(2.0), gap_px.max(2.0));
    let mut out = Vec::new();
    for seg in pts.windows(2) {
        let (x0, y0) = (f32::from(seg[0].x), f32::from(seg[0].y));
        let (dx, dy) = (f32::from(seg[1].x) - x0, f32::from(seg[1].y) - y0);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.5 { continue; }
        let mut d = 0.0_f32;
        while d < len {
            let d_end = (d + dash).min(len);
            let (t0, t1) = (d / len, d_end / len);
            out.push((point(px(x0 + dx * t0), px(y0 + dy * t0)), point(px(x0 + dx * t1), px(y0 + dy * t1))));
            d += dash + gap;
        }
    }
    out
}

fn domain_bounds(series: &[GlLineSeries]) -> Option<(f32, f32, f32, f32)> {
    let (mut x_min, mut x_max, mut y_min, mut y_max) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
    for s in series.iter().filter(|s| !s.hidden) {
        for &(x, y) in &s.points {
            x_min = x_min.min(x); x_max = x_max.max(x);
            y_min = y_min.min(y); y_max = y_max.max(y);
        }
    }
    if !x_min.is_finite() { return None; }
    if (x_max - x_min).abs() < f32::EPSILON { x_max = x_min + 1.0; }
    if (y_max - y_min).abs() < f32::EPSILON { y_max = y_min + 1.0; }
    Some((x_min, x_max, y_min.min(0.0), y_max))
}

fn paint_series_canvas(
    bounds: Bounds<Pixels>, series: &[LineSeriesPaint], filled: bool,
    threshold: Option<(f32, Hsla)>, grid_color: Hsla, window: &mut Window,
) {
    let (x0, y0) = (f32::from(bounds.origin.x) + 12.0, f32::from(bounds.origin.y) + 8.0);
    let (w, h) = ((f32::from(bounds.size.width) - 24.0).max(16.0), (f32::from(bounds.size.height) - 16.0).max(16.0));
    let (mut xmin, mut xmax, mut ymin, mut ymax) = (f32::INFINITY, f32::NEG_INFINITY, 0.0_f32, f32::NEG_INFINITY);
    for (pts, _, _) in series {
        for &(x, y) in pts { xmin = xmin.min(x); xmax = xmax.max(x); ymin = ymin.min(y); ymax = ymax.max(y); }
    }
    if !xmin.is_finite() { return; }
    if (xmax - xmin).abs() < f32::EPSILON { xmax = xmin + 1.0; }
    if (ymax - ymin).abs() < f32::EPSILON { ymax = ymin + 1.0; }
    let (sx, sy) = (ScaleLinear::new([xmin, xmax], [x0, x0 + w]), ScaleLinear::new([ymin, ymax], [y0 + h, y0]));
    for g in 0..=3 {
        let gy = y0 + h * (g as f32 / 3.0);
        let mut pb = PathBuilder::stroke(px(1.0));
        pb.move_to(point(px(x0), px(gy))); pb.line_to(point(px(x0 + w), px(gy)));
        if let Ok(p) = pb.build() { window.paint_path(p, grid_color); }
    }
    if let Some((ty, tcol)) = threshold && let Some(py_val) = sy.tick(&ty) {
        for (a, b) in dashed_segments(&[point(px(x0), px(py_val)), point(px(x0 + w), px(py_val))], 6.0, 4.0) {
            let mut pb = PathBuilder::stroke(px(1.5));
            pb.move_to(a); pb.line_to(b);
            if let Ok(p) = pb.build() { window.paint_path(p, tcol); }
        }
    }
    let baseline_y = y0 + h;
    for (pts, stroke, color) in series {
        let screen: Vec<Point<Pixels>> = pts.iter()
            .filter_map(|(x, y)| Some(point(px(sx.tick(x)?), px(sy.tick(y)?))))
            .collect();
        if screen.is_empty() { continue; }
        if filled && screen.len() >= 2 {
            let mut fill = PathBuilder::fill();
            fill.move_to(point(screen[0].x, px(baseline_y)));
            for &pt in &screen { fill.line_to(pt); }
            fill.line_to(point(screen.last().unwrap().x, px(baseline_y)));
            fill.close();
            if let Ok(p) = fill.build() { window.paint_path(p, color.opacity(0.22)); }
        }
        if screen.len() == 1 {
            let p0 = screen[0];
            let mut dot = PathBuilder::stroke(px(5.0));
            dot.move_to(p0); dot.line_to(point(p0.x + px(0.5), p0.y));
            if let Ok(p) = dot.build() { window.paint_path(p, *color); }
        } else if *stroke == SeriesStroke::Dashed {
            for (a, b) in dashed_segments(&screen, 6.0, 4.0) {
                let mut pb = PathBuilder::stroke(px(2.0));
                pb.move_to(a); pb.line_to(b);
                if let Ok(p) = pb.build() { window.paint_path(p, *color); }
            }
        } else {
            let mut pb = PathBuilder::stroke(px(2.0));
            pb.move_to(screen[0]);
            for &pt in &screen[1..] { pb.line_to(pt); }
            if let Ok(p) = pb.build() { window.paint_path(p, *color); }
        }
    }
}

/// Multi-series Pajamas line chart supporting solid & dashed strokes.
pub struct GlLineChart { id: ElementId, title: Option<SharedString>, series: Vec<GlLineSeries>, height_px: f32, threshold: Option<f32> }

impl GlLineChart {
    pub fn new(id: impl Into<ElementId>, series: Vec<GlLineSeries>) -> Self {
        Self { id: id.into(), title: None, series, height_px: 180.0, threshold: None }
    }
    pub fn title(mut self, t: impl Into<SharedString>) -> Self { self.title = Some(t.into()); self }
    pub fn height(mut self, h: f32) -> Self { self.height_px = h.max(60.0); self }
    pub fn threshold(mut self, y: f32) -> Self { self.threshold = Some(y); self }
    pub fn render(self, cx: &App) -> AnyElement { render_line_or_area(self.id, self.title, self.series, self.height_px, self.threshold, false, cx) }
}

/// Multi-series Pajamas area chart with semi-transparent fills and optional threshold line.
pub struct GlAreaChart { inner: GlLineChart }

impl GlAreaChart {
    pub fn new(id: impl Into<ElementId>, series: Vec<GlLineSeries>) -> Self { Self { inner: GlLineChart::new(id, series) } }
    pub fn title(mut self, t: impl Into<SharedString>) -> Self { self.inner = self.inner.title(t); self }
    pub fn height(mut self, h: f32) -> Self { self.inner = self.inner.height(h); self }
    pub fn threshold(mut self, y: f32) -> Self { self.inner = self.inner.threshold(y); self }
    pub fn render(self, cx: &App) -> AnyElement {
        render_line_or_area(self.inner.id, self.inner.title, self.inner.series, self.inner.height_px, self.inner.threshold, true, cx)
    }
}

fn render_line_or_area(
    id: ElementId, title: Option<SharedString>, series: Vec<GlLineSeries>,
    height_px: f32, threshold: Option<f32>, filled: bool, cx: &App,
) -> AnyElement {
    let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
    let mut frame = GlChart::new(id.clone());
    if let Some(ttl) = title { frame = frame.title(ttl); }
    if domain_bounds(&series).is_none() { return frame.empty_message("No chart data").render(cx); }

    let legend_items: Vec<GlChartLegendItem> = series.iter().enumerate().map(|(ix, s)| {
        let color = s.color_override.unwrap_or_else(|| DataVizPalette::categorical(ix, dark));
        let ys: Vec<f32> = s.points.iter().map(|(_, y)| *y).collect();
        GlChartLegendItem { label: s.name.clone(), color, swatch: SeriesSwatch::Line(s.stroke), hidden: s.hidden, stats: compute_series_stats(&ys) }
    }).collect();

    let paint_data: Vec<LineSeriesPaint> = series.into_iter().enumerate()
        .filter(|(_, s)| !s.hidden)
        .map(|(ix, s)| (s.points, s.stroke, s.color_override.unwrap_or_else(|| DataVizPalette::categorical(ix, dark))))
        .collect();
    let grid = t.border_subtle.hsla();
    let thresh = threshold.map(|y| (y, t.status_danger_icon.hsla()));
    let cnv = canvas(|_, _, _| (), move |b, _, w, _| paint_series_canvas(b, &paint_data, filled, thresh, grid, w)).w_full().h(px(height_px));
    frame.body(cnv).legend(GlChartLegend::new(ElementId::NamedChild(id.into(), "leg".into()), legend_items).render(cx)).render(cx)
}

/// Compact inline Pajamas sparkline area/line micro-chart.
pub struct GlSparklineChart { values: Vec<f32>, width_px: f32, height_px: f32, color: Option<Hsla> }
impl GlSparklineChart {
    pub fn new(values: Vec<f32>) -> Self { Self { values, width_px: 120.0, height_px: 32.0, color: None } }
    pub fn size(mut self, w: f32, h: f32) -> Self { self.width_px = w.max(24.0); self.height_px = h.max(16.0); self }
    pub fn color(mut self, c: Hsla) -> Self { self.color = Some(c); self }
    pub fn render(self, cx: &App) -> AnyElement {
        let color = self.color.unwrap_or_else(|| DataVizPalette::categorical(0, cx.pajamas_is_dark()));
        let pts: Vec<(f32, f32)> = self.values.into_iter().enumerate().map(|(i, v)| (i as f32, v)).collect();
        let data = vec![(pts, SeriesStroke::Solid, color)];
        let clear = gpui_kit::transparent_black();
        div().w(px(self.width_px)).h(px(self.height_px)).child(
            canvas(|_, _, _| (), move |b, _, w, _| paint_series_canvas(b, &data, true, None, clear, w)).size_full(),
        ).into_any_element()
    }
}
