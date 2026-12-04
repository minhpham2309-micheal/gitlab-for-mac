//! Vector polyline & cubic sampling with `stroke-dasharray` / `stroke-dashoffset`
//! partial-path rendering on GPUI `PathBuilder`.

use gpui_kit::{point, px, Bounds, Hsla, PathBuilder, Pixels, Point, Window};

/// Sampled 2D polyline in normalized viewBox coordinates with precomputed arc lengths.
#[derive(Debug, Clone)]
pub struct StrokePolyline {
    points: Vec<(f32, f32)>,
    cum_len: Vec<f32>,
}

impl StrokePolyline {
    pub fn from_points(points: &[(f32, f32)]) -> Self {
        let mut cum_len = Vec::with_capacity(points.len());
        let mut total = 0.0_f32;
        for (idx, pt) in points.iter().enumerate() {
            if idx > 0 {
                let prev = points[idx - 1];
                total += (pt.0 - prev.0).hypot(pt.1 - prev.1);
            }
            cum_len.push(total);
        }
        Self { points: points.to_vec(), cum_len }
    }

    pub fn from_cubic(
        p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), segments: usize,
    ) -> Self {
        let n = segments.max(2);
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let inv = 1.0 - t;
                let x = inv.powi(3) * p0.0 + 3.0 * inv * inv * t * p1.0
                    + 3.0 * inv * t * t * p2.0 + t.powi(3) * p3.0;
                let y = inv.powi(3) * p0.1 + 3.0 * inv * inv * t * p1.1
                    + 3.0 * inv * t * t * p2.1 + t.powi(3) * p3.1;
                (x, y)
            })
            .collect();
        Self::from_points(&pts)
    }

    pub fn from_arc(cx: f32, cy: f32, radius: f32, start_rad: f32, end_rad: f32, segments: usize) -> Self {
        let n = segments.max(4);
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let a = start_rad + (end_rad - start_rad) * (i as f32 / n as f32);
                (cx + radius * a.cos(), cy + radius * a.sin())
            })
            .collect();
        Self::from_points(&pts)
    }

    pub fn length(&self) -> f32 { self.cum_len.last().copied().unwrap_or(0.0) }

    /// Interpolate the `(x, y)` coordinate at exact arc-length `dist`.
    pub fn point_at_distance(&self, dist: f32) -> Option<(f32, f32)> {
        if self.points.is_empty() { return None; }
        let total = self.length();
        let d = dist.clamp(0.0, total);
        if d <= 0.0 { return Some(self.points[0]); }
        if d >= total { return self.points.last().copied(); }
        for i in 1..self.points.len() {
            let d1 = self.cum_len[i];
            if d <= d1 {
                let d0 = self.cum_len[i - 1];
                let frac = ((d - d0) / (d1 - d0).max(1e-6)).clamp(0.0, 1.0);
                let ((x0, y0), (x1, y1)) = (self.points[i - 1], self.points[i]);
                return Some((x0 + (x1 - x0) * frac, y0 + (y1 - y0) * frac));
            }
        }
        self.points.last().copied()
    }

    /// Extract sub-polyline covering arc-length range `[start_dist, end_dist]`.
    pub fn slice_range(&self, start_dist: f32, end_dist: f32) -> Vec<(f32, f32)> {
        let total = self.length();
        let s = start_dist.clamp(0.0, total);
        let e = end_dist.clamp(0.0, total);
        if total <= 1e-6 || e <= s + 1e-5 {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Some(p) = self.point_at_distance(s) {
            out.push(p);
        }
        for (i, &d) in self.cum_len.iter().enumerate() {
            if d > s && d < e {
                out.push(self.points[i]);
            }
        }
        if let Some(p) = self.point_at_distance(e) {
            out.push(p);
        }
        out
    }

    /// Split polyline according to SVG `stroke-dasharray` (`dash_len`, `gap_len`) & `dash_offset`.
    pub fn dasharray_segments(
        &self,
        dash_len: f32,
        gap_len: f32,
        dash_offset: f32,
    ) -> Vec<Vec<(f32, f32)>> {
        let total = self.length();
        let period = dash_len + gap_len;
        if total <= 1e-6 || dash_len <= 1e-6 || period <= 1e-6 {
            return Vec::new();
        }
        let mut start = -dash_offset.rem_euclid(period);
        let mut segments = Vec::new();
        while start < total {
            let seg_s = start.max(0.0);
            let seg_e = (start + dash_len).min(total);
            if seg_e > seg_s + 1e-5 {
                let pts = self.slice_range(seg_s, seg_e);
                if pts.len() >= 2 {
                    segments.push(pts);
                }
            }
            start += period;
        }
        segments
    }
}

/// Rotate point `pt` around `center` by `angle_rad` clockwise.
pub fn rotate_pt(pt: (f32, f32), center: (f32, f32), angle_rad: f32) -> (f32, f32) {
    let (s, c) = angle_rad.sin_cos();
    let dx = pt.0 - center.0;
    let dy = pt.1 - center.1;
    (center.0 + dx * c - dy * s, center.1 + dx * s + dy * c)
}

/// Scale point `pt` around `center` by `(sx, sy)`.
pub fn scale_pt(pt: (f32, f32), center: (f32, f32), sx: f32, sy: f32) -> (f32, f32) {
    (center.0 + (pt.0 - center.0) * sx, center.1 + (pt.1 - center.1) * sy)
}

pub fn map_vb(pt: (f32, f32), bounds: Bounds<Pixels>, viewbox: f32) -> Point<Pixels> {
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    let s = w.min(h) / viewbox;
    let ox: f32 = bounds.origin.x.into();
    let oy: f32 = bounds.origin.y.into();
    point(px(ox + (w - s * viewbox) * 0.5 + pt.0 * s), px(oy + (h - s * viewbox) * 0.5 + pt.1 * s))
}

/// Paint a polyline in viewBox space onto GPUI `Window` via `PathBuilder::stroke`.
pub fn paint_polyline(
    pts: &[(f32, f32)],
    bounds: Bounds<Pixels>,
    viewbox: f32,
    stroke_vb: f32,
    color: Hsla,
    window: &mut Window,
) {
    if pts.len() < 2 {
        return;
    }
    let d: f32 = bounds.size.width.min(bounds.size.height).into();
    if d <= 0.0 {
        return;
    }
    let stroke_px = (stroke_vb * (d / viewbox)).max(1.0);
    let mut pb = PathBuilder::stroke(px(stroke_px));
    pb.move_to(map_vb(pts[0], bounds, viewbox));
    for &p in &pts[1..] {
        pb.line_to(map_vb(p, bounds, viewbox));
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Paint fractional slice `[frac_start, frac_end]` (in `0.0..=1.0`) of a [`StrokePolyline`].
#[allow(clippy::too_many_arguments)]
pub fn paint_partial_stroke(
    poly: &StrokePolyline,
    frac_start: f32,
    frac_end: f32,
    bounds: Bounds<Pixels>,
    viewbox: f32,
    stroke_vb: f32,
    color: Hsla,
    window: &mut Window,
) {
    let len = poly.length();
    let pts = poly.slice_range(frac_start.clamp(0.0, 1.0) * len, frac_end.clamp(0.0, 1.0) * len);
    paint_polyline(&pts, bounds, viewbox, stroke_vb, color, window);
}
