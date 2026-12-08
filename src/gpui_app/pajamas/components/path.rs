//! Pajamas `GlPath` interlocking chevron workflow stage bar painted via GPUI `PathBuilder`.

use std::rc::Rc;

use gpui_kit::{
    canvas, div, point, px, AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, ParentElement as _, PathBuilder, Pixels, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::{child_id, keyed_focus_handle, ActionColors};

type PathSelectCb = Rc<dyn Fn(usize, &SharedString, &mut Window, &mut App)>;

/// Single workflow stage displayed in [`GlPath`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlPathItem {
    pub id: SharedString,
    pub title: SharedString,
    pub metric: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub disabled: bool,
}

impl GlPathItem {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self { id: id.into(), title: title.into(), metric: None, icon: None, disabled: false }
    }
    pub fn metric(mut self, metric: impl Into<SharedString>) -> Self { self.metric = Some(metric.into()); self }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
}

/// Pajamas interlocking chevron workflow path with metric subtitles and horizontal scroll arrows.
pub struct GlPath {
    id: ElementId,
    items: Vec<GlPathItem>,
    selected_index: usize,
    on_select: Option<PathSelectCb>,
}

impl GlPath {
    pub fn new(id: impl Into<ElementId>, items: Vec<GlPathItem>, selected_index: usize) -> Self {
        Self { id: id.into(), items, selected_index, on_select: None }
    }
    pub fn on_select(
        mut self,
        f: impl Fn(usize, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let count = self.items.len();
        let active_ix = self.selected_index.min(count.saturating_sub(1));
        let handle = window.use_keyed_state(child_id(&self.id, "path-scroll"), cx, |_, _| ScrollHandle::new()).read(cx).clone();
        let (neutral, selected_colors) = (ActionColors::resolve(false, dark), ActionColors::resolve(true, dark));

        let mut track = div()
            .id(child_id(&self.id, "track"))
            .role(Role::TabList).flex().items_center().overflow_x_scroll().track_scroll(&handle).gap(px(2.0));

        for (ix, item) in self.items.into_iter().enumerate() {
            let selected = ix == active_ix;
            let c = if selected { selected_colors } else { neutral };
            let sub_fg = if selected { c.fg } else { t.text_subtle.hsla() };
            let (notch_left, tip_right) = (ix > 0, ix + 1 < count);

            let sid = child_id(&self.id, format!("stage-{ix}"));
            let fh = keyed_focus_handle(&sid, "fh", None, window, cx);
            let hov_st = window.use_keyed_state(child_id(&sid, "hov"), cx, |_, _| false);
            let is_hovered = !item.disabled && *hov_st.read(cx);
            let fill = if is_hovered { c.hover_bg } else { c.bg };

            let bg_canvas = canvas(
                |_, _, _| (),
                move |bounds: Bounds<Pixels>, _, w, _| paint_chevron(bounds, notch_left, tip_right, fill, w),
            )
            .absolute().inset_0();

            let mut title_row = div().flex().items_center().gap(px(SpacingScale::S2));
            if let Some(icon) = item.icon {
                title_row = title_row.child(GlIcon::new(icon).size(GlIconSize::Px16).color(c.fg).build(cx));
            }
            title_row = title_row.child(
                div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight())
                    .text_color(c.fg).child(item.title),
            );

            let mut label_col = div().flex().flex_col().items_center().justify_center().gap(px(1.0)).child(title_row);
            if let Some(metric) = item.metric {
                label_col = label_col.child(div().text_size(TypeScale::S100.px()).text_color(sub_fg).child(metric));
            }

            let mut stage = div()
                .id(sid).role(Role::Tab).aria_selected(selected).relative().flex_shrink_0()
                .min_w(px(120.0)).h(px(48.0)).rounded_l(BorderRadius::Md.px())
                .pl(px(if notch_left { 20.0 } else { 16.0 })).pr(px(if tip_right { 20.0 } else { 16.0 }))
                .flex().items_center().justify_center().child(bg_canvas).child(label_col);

            if !item.disabled {
                let on_sel = self.on_select.clone();
                let on_sel_key = self.on_select.clone();
                let item_id = item.id.clone();
                let item_id_key = item.id;
                stage = stage
                    .track_focus(&fh)
                    .cursor_pointer()
                    .on_hover(move |hovered, _, cx| {
                        hov_st.update(cx, |v, cx| { if *v != *hovered { *v = *hovered; cx.notify(); } });
                    })
                    .focus(move |s| s.shadow(FocusRing::shadows(dark)))
                    .on_click(move |_, w, cx| {
                        if let Some(cb) = &on_sel { cb(ix, &item_id, w, cx); }
                    })
                    .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                        if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                            if let Some(cb) = &on_sel_key { cb(ix, &item_id_key, w, cx); }
                            cx.stop_propagation();
                        }
                    });
            } else {
                stage = stage.opacity(0.5);
            }
            track = track.child(stage);
        }

        let nav = |suffix: &'static str, icon: &'static str, label: &'static str, delta: f32, h: ScrollHandle, window: &mut Window, cx: &mut App| {
            let bid = child_id(&self.id, suffix);
            let fh = keyed_focus_handle(&bid, "fh", None, window, cx);
            div()
                .id(bid).role(Role::Button).aria_label(label).track_focus(&fh)
                .p(px(SpacingScale::S2)).rounded(BorderRadius::Lg.px())
                .cursor_pointer().hover(move |s| s.bg(t.bg_subtle.hsla()))
                .focus(move |s| s.shadow(FocusRing::shadows(dark)))
                .child(GlIcon::new(icon).size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx))
                .on_click(move |_, _, _| { let mut o = h.offset(); o.x = (o.x + px(delta)).min(px(0.0)); h.set_offset(o); })
        };

        let prev_btn = nav("path-prev", "chevron-left", "Scroll path left", 140.0, handle.clone(), window, cx);
        let next_btn = nav("path-next", "chevron-right", "Scroll path right", -140.0, handle, window, cx);
        div()
            .id(self.id).flex().items_center().w_full().gap(px(SpacingScale::S1))
            .child(prev_btn)
            .child(div().flex_1().min_w_0().child(track))
            .child(next_btn)
            .into_any_element()
    }
}

fn paint_chevron(
    bounds: Bounds<Pixels>,
    notch_left: bool,
    tip_right: bool,
    fill: Hsla,
    window: &mut Window,
) {
    let (x0, y0) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (w, h) = (f32::from(bounds.size.width).max(12.0), f32::from(bounds.size.height).max(12.0));
    let tip = (h * 0.28).min(12.0);
    let (mid_y, x_right, y_bot) = (y0 + h * 0.5, x0 + w, y0 + h);
    let pts = [
        point(px(x0), px(y0)),
        point(px(if tip_right { x_right - tip } else { x_right }), px(y0)),
        point(px(x_right), px(mid_y)),
        point(px(if tip_right { x_right - tip } else { x_right }), px(y_bot)),
        point(px(x0), px(y_bot)),
        point(px(if notch_left { x0 + tip } else { x0 }), px(mid_y)),
    ];
    let mut pb = PathBuilder::fill();
    pb.move_to(pts[0]);
    for &p in &pts[1..] { pb.line_to(p); }
    pb.close();
    if let Ok(path) = pb.build() { window.paint_path(path, fill); }
}
