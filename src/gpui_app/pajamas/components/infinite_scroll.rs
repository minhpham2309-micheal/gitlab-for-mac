//! Pajamas `GlInfiniteScroll` (`[deprecated]` in Pajamas — prefer [`super::GlKeysetPagination`]).
//!
//! Bottom-sentinel loader displaying fetched vs total counts, spinner while loading,
//! and an explicit "Load more" trigger alongside automatic bottom-edge detection.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    base::ElementExt as _, div, px, AnyElement, App, Bounds, ElementId, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{SpacingScale, TypeScale};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::button::{GlButton, GlButtonCategory, GlButtonSize};
use super::child_id;

type LoadMoreCb = Rc<dyn Fn(&mut Window, &mut App)>;

const BOTTOM_REACHED_THROTTLE: Duration = Duration::from_millis(400);

#[derive(Default)]
struct InfiniteScrollThrottle(HashMap<ElementId, Instant>);

impl Global for InfiniteScrollThrottle {}

/// Deprecation advisory matching `design.gitlab.com/components/infinite-scroll`.
pub const INFINITE_SCROLL_DEPRECATION_NOTE: &str =
    "GlInfiniteScroll is deprecated in Pajamas; prefer GlKeysetPagination.";

/// Bottom-sentinel infinite scroll container with loading indicator & manual fallback trigger.
pub struct GlInfiniteScroll {
    id: ElementId,
    fetched_items: usize,
    total_items: Option<usize>,
    loading: bool,
    has_more: bool,
    max_height_px: Option<f32>,
    content: Option<AnyElement>,
    on_bottom_reached: Option<LoadMoreCb>,
}

impl GlInfiniteScroll {
    pub fn new(id: impl Into<ElementId>, fetched_items: usize) -> Self {
        Self {
            id: id.into(), fetched_items, total_items: None, loading: false,
            has_more: true, max_height_px: None, content: None, on_bottom_reached: None,
        }
    }
    pub fn total_items(mut self, total: usize) -> Self { self.total_items = Some(total); self }
    pub fn loading(mut self, l: bool) -> Self { self.loading = l; self }
    pub fn has_more(mut self, more: bool) -> Self { self.has_more = more; self }
    pub fn max_height(mut self, height_px: f32) -> Self { self.max_height_px = Some(height_px.max(64.0)); self }
    pub fn content(mut self, el: impl IntoElement) -> Self { self.content = Some(el.into_any_element()); self }
    pub fn on_bottom_reached(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_bottom_reached = Some(Rc::new(f)); self
    }

    pub fn summary_label(&self) -> SharedString {
        match self.total_items {
            Some(total) => format!("Showing {} of {total} items", self.fetched_items).into(),
            None => format!("Showing {} items", self.fetched_items).into(),
        }
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let summary = self.summary_label();
        let container_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
        let bounds_writer = container_bounds.clone();
        let mut wrap = div()
            .id(self.id.clone())
            .w_full()
            .overflow_x_hidden()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(SpacingScale::S3))
            .on_prepaint(move |b, _, _| bounds_writer.set(Some(b)));
        if let Some(max_h) = self.max_height_px {
            wrap = wrap.max_h(px(max_h));
        }
        if let Some(content) = self.content { wrap = wrap.child(content); }

        let mut footer = div()
            .w_full()
            .mt(px(SpacingScale::S3))
            .py(px(SpacingScale::S3))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(SpacingScale::S3))
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_size(TypeScale::S100.px())
                    .text_color(t.text_subtle.hsla())
                    .child(summary),
            );

        if self.loading {
            footer = footer.child(
                GlLoadingIcon::new(child_id(&self.id, "spin")).size(GlLoadingSize::Sm).render(cx),
            );
        } else if self.has_more {
            let throttle_key = self.id.clone();
            let cb_btn = self.on_bottom_reached.clone();
            let cb_sentinel = self.on_bottom_reached;
            let sentinel = div()
                .id(child_id(&self.id, "sentinel"))
                .on_prepaint(move |bounds, window, cx| {
                    let limit_y = container_bounds
                        .get()
                        .map(|b| b.bottom())
                        .unwrap_or_else(|| window.viewport_size().height);
                    if bounds.origin.y <= limit_y + px(64.0) && let Some(cb) = &cb_sentinel {
                        let now = Instant::now();
                        let allowed = cx
                            .try_global::<InfiniteScrollThrottle>()
                            .and_then(|m| m.0.get(&throttle_key))
                            .is_none_or(|prev| now.duration_since(*prev) >= BOTTOM_REACHED_THROTTLE);
                        if allowed {
                            let cb = cb.clone();
                            let key = throttle_key.clone();
                            window.defer(cx, move |w, cx| {
                                let mut map = cx
                                    .try_global::<InfiniteScrollThrottle>()
                                    .map(|m| m.0.clone())
                                    .unwrap_or_default();
                                map.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(60));
                                map.insert(key, now);
                                cx.set_global(InfiniteScrollThrottle(map));
                                cb(w, cx);
                            });
                        }
                    }
                })
                .child(
                    GlButton::new(child_id(&self.id, "load-more"))
                        .label("Load more").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                        .on_click(move |_, w, cx| if let Some(cb) = &cb_btn { cb(w, cx); })
                        .render(cx),
                );
            footer = footer.child(sentinel);
        }

        wrap.child(footer).into_any_element()
    }
}
