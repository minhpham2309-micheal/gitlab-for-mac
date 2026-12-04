//! Pajamas `GlIntersectionObserver` viewport visibility detector built on GPUI prepaint bounds.

use std::rc::Rc;

use gpui_kit::{
    base::ElementExt as _, div, point, px, AnyElement, App, Bounds, ElementId,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Window,
};

type VisCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Pure intersection check between `viewport` and `target` expanded by `root_margin_px`.
pub fn is_bounds_intersecting(viewport: Bounds<Pixels>, target: Bounds<Pixels>, root_margin_px: f32) -> bool {
    let m = px(root_margin_px);
    let vx0 = viewport.origin.x - m;
    let vy0 = viewport.origin.y - m;
    let vx1 = viewport.origin.x + viewport.size.width + m;
    let vy1 = viewport.origin.y + viewport.size.height + m;

    let tx0 = target.origin.x;
    let ty0 = target.origin.y;
    let tx1 = target.origin.x + target.size.width;
    let ty1 = target.origin.y + target.size.height;

    tx1 >= vx0 && tx0 <= vx1 && ty1 >= vy0 && ty0 <= vy1
}

/// Emits `on_appear` / `on_disappear` when a child enters or leaves the window viewport.
pub struct GlIntersectionObserver {
    id: ElementId,
    root_margin_px: f32,
    child: Option<AnyElement>,
    on_appear: Option<VisCb>,
    on_disappear: Option<VisCb>,
}

impl GlIntersectionObserver {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), root_margin_px: 0.0, child: None, on_appear: None, on_disappear: None }
    }
    pub fn root_margin_px(mut self, margin: f32) -> Self { self.root_margin_px = margin; self }
    pub fn child(mut self, el: impl IntoElement) -> Self { self.child = Some(el.into_any_element()); self }
    pub fn on_appear(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_appear = Some(Rc::new(f)); self
    }
    pub fn on_disappear(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_disappear = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let vis_id = ElementId::NamedChild(self.id.clone().into(), "visible".into());
        let vis_state = window.use_keyed_state(vis_id, cx, |_, _| Option::<bool>::None);
        let margin = self.root_margin_px;
        let (on_app, on_dis) = (self.on_appear, self.on_disappear);

        let mut wrap = div().id(self.id).on_prepaint(move |bounds, window, cx| {
            let vp = Bounds::new(point(px(0.0), px(0.0)), window.viewport_size());
            let now_vis = is_bounds_intersecting(vp, bounds, margin);
            let prev = *vis_state.read(cx);
            if prev != Some(now_vis) {
                vis_state.update(cx, |s, _| *s = Some(now_vis));
                if now_vis {
                    if let Some(cb) = &on_app { cb(window, cx); }
                } else if let Some(cb) = &on_dis {
                    cb(window, cx);
                }
            }
        });
        if let Some(child) = self.child { wrap = wrap.child(child); }
        wrap.into_any_element()
    }
}
