//! Pajamas `GlGraphCanvas` pattern: pan/zoom DAG canvas with cubic Bezier edges,
//! node cards, zoom controls, and fit-to-view math.

use std::{collections::HashMap, rc::Rc};

use gpui_kit::{
    canvas, div, point, px, AnyElement, App, Bounds, ClickEvent, ElementId, Hsla,
    InteractiveElement as _, IntoElement as _, ParentElement as _, PathBuilder, Pixels, Point,
    SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{
    GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Pan/zoom viewport transform for [`GlGraphCanvas`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphViewport { pub zoom: f32, pub pan_x: f32, pub pan_y: f32 }

impl Default for GraphViewport {
    fn default() -> Self { Self { zoom: 1.0, pan_x: 0.0, pan_y: 0.0 } }
}

impl GraphViewport {
    pub const MIN_ZOOM: f32 = 0.25;
    pub const MAX_ZOOM: f32 = 2.5;

    pub fn clamped_zoom(z: f32) -> f32 { z.clamp(Self::MIN_ZOOM, Self::MAX_ZOOM) }
    pub fn zoom_in(&mut self) { self.zoom = Self::clamped_zoom(self.zoom * 1.2); }
    pub fn zoom_out(&mut self) { self.zoom = Self::clamped_zoom(self.zoom / 1.2); }
    pub fn pan_by(&mut self, dx: f32, dy: f32) { self.pan_x += dx; self.pan_y += dy; }
    pub fn project(&self, x: f32, y: f32) -> (f32, f32) { (x * self.zoom + self.pan_x, y * self.zoom + self.pan_y) }

    /// Compute pan/zoom fitting all nodes inside `(canvas_w, canvas_h)` with `pad` px margin.
    pub fn fit_to_nodes(nodes: &[GraphNode], canvas_w: f32, canvas_h: f32, pad: f32) -> Self {
        if nodes.is_empty() { return Self::default(); }
        let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
        let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for n in nodes {
            min_x = min_x.min(n.x); min_y = min_y.min(n.y);
            max_x = max_x.max(n.x + n.width); max_y = max_y.max(n.y + n.height);
        }
        let bw = (max_x - min_x).max(1.0);
        let bh = (max_y - min_y).max(1.0);
        let avail_w = (canvas_w - pad * 2.0).max(32.0);
        let avail_h = (canvas_h - pad * 2.0).max(32.0);
        let zoom = Self::clamped_zoom((avail_w / bw).min(avail_h / bh));
        let pan_x = pad - min_x * zoom + (avail_w - bw * zoom) * 0.5;
        let pan_y = pad - min_y * zoom + (avail_h - bh * zoom) * 0.5;
        Self { zoom, pan_x, pan_y }
    }
}

/// Sample `steps + 1` points along a cubic Bezier curve (`p0 -> p1 -> p2 -> p3`).
pub fn cubic_bezier_points(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), steps: usize) -> Vec<(f32, f32)> {
    let n = steps.max(4);
    (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        let (a, b, c, d) = (mt * mt * mt, 3.0 * mt * mt * t, 3.0 * mt * t * t, t * t * t);
        (a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1)
    }).collect()
}

/// Node card inside [`GlGraphCanvas`].
#[derive(Debug, Clone)]
pub struct GraphNode {
    pub id: SharedString, pub title: SharedString, pub subtitle: Option<SharedString>,
    pub x: f32, pub y: f32, pub width: f32, pub height: f32, pub badge: Option<(SharedString, GlBadgeVariant)>,
}

/// Directed Bezier edge connecting `from` node right edge to `to` node left edge.
#[derive(Debug, Clone)]
pub struct GraphEdge { pub from: SharedString, pub to: SharedString, pub highlighted: bool }

type ZoomActionCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Interactive Pajamas Graph Canvas (`design.gitlab.com/patterns/graph-canvas`).
pub struct GlGraphCanvas {
    id: ElementId,
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
    viewport: GraphViewport,
    height_px: f32,
    on_zoom_in: Option<ZoomActionCb>,
    on_zoom_out: Option<ZoomActionCb>,
    on_fit: Option<ZoomActionCb>,
}

impl GlGraphCanvas {
    pub fn new(id: impl Into<ElementId>, nodes: Vec<GraphNode>, edges: Vec<GraphEdge>) -> Self {
        Self { id: id.into(), nodes, edges, viewport: GraphViewport::default(), height_px: 280.0, on_zoom_in: None, on_zoom_out: None, on_fit: None }
    }
    pub fn viewport(mut self, vp: GraphViewport) -> Self { self.viewport = vp; self }
    pub fn height(mut self, h: f32) -> Self { self.height_px = h.max(120.0); self }
    pub fn on_zoom_in(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_zoom_in = Some(Rc::new(f)); self }
    pub fn on_zoom_out(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_zoom_out = Some(Rc::new(f)); self }
    pub fn on_fit(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_fit = Some(Rc::new(f)); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let vp = self.viewport;
        let lookup: HashMap<SharedString, (f32, f32, f32, f32)> = self.nodes.iter()
            .map(|n| (n.id.clone(), (n.x, n.y, n.width, n.height))).collect();
        type EdgeCurve = (Vec<(f32, f32)>, Hsla, f32);
        let edge_curves: Vec<EdgeCurve> = self.edges.iter().filter_map(|e| {
            let &(fx, fy, fw, fh) = lookup.get(&e.from)?;
            let &(tx, ty, _tw, th) = lookup.get(&e.to)?;
            let p0 = vp.project(fx + fw, fy + fh * 0.5);
            let p3 = vp.project(tx, ty + th * 0.5);
            let dx = ((p3.0 - p0.0).abs() * 0.5).max(24.0 * vp.zoom);
            let pts = cubic_bezier_points(p0, (p0.0 + dx, p0.1), (p3.0 - dx, p3.1), p3, 18);
            let col = if e.highlighted { t.btn_confirm_bg.hsla() } else { t.border_strong.hsla() };
            Some((pts, col, if e.highlighted { 2.2 } else { 1.4 }))
        }).collect();

        let edge_layer = canvas(|_, _, _| (), move |b: Bounds<Pixels>, _, w: &mut Window, _| {
            let (ox, oy) = (f32::from(b.origin.x), f32::from(b.origin.y));
            for (pts, col, sw) in &edge_curves {
                if pts.len() < 2 { continue; }
                let mut pb = PathBuilder::stroke(px(*sw));
                pb.move_to(point(px(ox + pts[0].0), px(oy + pts[0].1)));
                for &(x, y) in &pts[1..] { pb.line_to(Point::new(px(ox + x), px(oy + y))); }
                if let Ok(p) = pb.build() { w.paint_path(p, *col); }
            }
        }).absolute().inset_0().size_full();

        let mut root = div().id(self.id.clone()).relative().w_full().h(px(self.height_px))
            .rounded(BorderRadius::Lg.px()).border_1().border_color(t.border_default.hsla())
            .bg(t.bg_subtle.hsla()).overflow_hidden().child(edge_layer);

        for (ix, n) in self.nodes.into_iter().enumerate() {
            let (px_x, px_y) = vp.project(n.x, n.y);
            let mut card = div().absolute().left(px(px_x)).top(px(px_y)).w(px(n.width * vp.zoom)).h(px(n.height * vp.zoom))
                .px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).rounded(BorderRadius::Md.px())
                .border_1().border_color(t.border_default.hsla()).bg(t.bg_default.hsla())
                .flex().flex_col().justify_center().gap(px(2.0)).overflow_hidden()
                .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).truncate().child(n.title));
            if let Some(sub) = n.subtitle {
                card = card.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).truncate().child(sub));
            }
            if let Some((lbl, var)) = n.badge {
                card = card.child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), format!("nb-{ix}").into())).label(lbl).variant(var).render(cx));
            }
            root = root.child(card);
        }

        let mut z_out = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "zo".into())).icon("dash").category(GlButtonCategory::Secondary).size(GlButtonSize::Small);
        if let Some(cb) = self.on_zoom_out { z_out = z_out.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        let mut z_in = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "zi".into())).icon("plus").category(GlButtonCategory::Secondary).size(GlButtonSize::Small);
        if let Some(cb) = self.on_zoom_in { z_in = z_in.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        let mut fit = GlButton::new(ElementId::NamedChild(self.id.into(), "zf".into())).label("Fit").category(GlButtonCategory::Secondary).size(GlButtonSize::Small);
        if let Some(cb) = self.on_fit { fit = fit.on_click(move |ev, w, cx| cb(ev, w, cx)); }

        root.child(
            div().absolute().right(px(SpacingScale::S3)).bottom(px(SpacingScale::S3))
                .flex().items_center().gap(px(4.0)).p(px(4.0)).rounded(BorderRadius::Md.px())
                .bg(t.bg_default.hsla()).border_1().border_color(t.border_default.hsla())
                .child(z_out.render(cx))
                .child(div().px(px(6.0)).text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(format!("{}%", (vp.zoom * 100.0).round() as i32)))
                .child(z_in.render(cx))
                .child(fit.render(cx)),
        ).into_any_element()
    }
}
