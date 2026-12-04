//! Pajamas `GlInfiniteScroll` (`[deprecated]` in Pajamas — prefer [`super::GlKeysetPagination`]).
//!
//! Bottom-sentinel loader displaying fetched vs total counts, spinner while loading,
//! and an explicit "Load more" trigger alongside automatic bottom-edge detection.

use std::rc::Rc;

use gpui_kit::{
    base::ElementExt as _, div, px, AnyElement, App, ElementId, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{SpacingScale, TypeScale};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::button::{GlButton, GlButtonCategory, GlButtonSize};

type LoadMoreCb = Rc<dyn Fn(&mut Window, &mut App)>;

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
    content: Option<AnyElement>,
    on_bottom_reached: Option<LoadMoreCb>,
}

impl GlInfiniteScroll {
    pub fn new(id: impl Into<ElementId>, fetched_items: usize) -> Self {
        Self {
            id: id.into(), fetched_items, total_items: None, loading: false,
            has_more: true, content: None, on_bottom_reached: None,
        }
    }
    pub fn total_items(mut self, total: usize) -> Self { self.total_items = Some(total); self }
    pub fn loading(mut self, l: bool) -> Self { self.loading = l; self }
    pub fn has_more(mut self, more: bool) -> Self { self.has_more = more; self }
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
        let mut wrap = div().id(self.id.clone()).w_full().flex().flex_col().gap(px(SpacingScale::S3));
        if let Some(content) = self.content { wrap = wrap.child(content); }

        let mut footer = div()
            .w_full().py(px(SpacingScale::S3)).flex().items_center().justify_between()
            .gap(px(SpacingScale::S3)).border_t_1().border_color(t.border_subtle.hsla())
            .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(summary));

        if self.loading {
            footer = footer.child(
                GlLoadingIcon::new(ElementId::NamedChild(self.id.clone().into(), "spin".into()))
                    .size(GlLoadingSize::Sm).render(cx),
            );
        } else if self.has_more {
            let cb_btn = self.on_bottom_reached.clone();
            let cb_sentinel = self.on_bottom_reached;
            let sentinel = div()
                .id(ElementId::NamedChild(self.id.clone().into(), "sentinel".into()))
                .on_prepaint(move |bounds, window, cx| {
                    let vp_h = window.viewport_size().height;
                    if bounds.origin.y <= vp_h + px(64.0) && let Some(cb) = &cb_sentinel {
                        cb(window, cx);
                    }
                })
                .child(
                    GlButton::new(ElementId::NamedChild(self.id.into(), "load-more".into()))
                        .label("Load more").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                        .on_click(move |_, w, cx| if let Some(cb) = &cb_btn { cb(w, cx); })
                        .render(cx),
                );
            footer = footer.child(sentinel);
        }

        wrap.child(footer).into_any_element()
    }
}
