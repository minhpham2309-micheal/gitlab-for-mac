//! Pajamas `GlPagination` (numbered + smart ellipsis + compact) and `GlKeysetPagination`.

use std::rc::Rc;

use gpui_kit::{
    div, prelude::FluentBuilder as _, px, AnyElement, App, ClickEvent, ElementId,
    InteractiveElement as _, IntoElement as _, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::button::{GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant};

type PageChangeCb = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type StepCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Entry emitted by [`compute_page_window`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlPageItem { Page(usize), Ellipsis }

/// Compute 1-based page numbers with smart ellipsis compression around `current`.
pub fn compute_page_window(current: usize, total_pages: usize, sibling_count: usize) -> Vec<GlPageItem> {
    if total_pages == 0 { return Vec::new(); }
    let cur = current.clamp(1, total_pages);
    if total_pages <= sibling_count * 2 + 5 {
        return (1..=total_pages).map(GlPageItem::Page).collect();
    }
    let left = cur.saturating_sub(sibling_count).max(2);
    let right = (cur + sibling_count).min(total_pages - 1);
    let mut out = vec![GlPageItem::Page(1)];
    if left > 2 { out.push(GlPageItem::Ellipsis); }
    for p in left..=right { out.push(GlPageItem::Page(p)); }
    if right < total_pages - 1 { out.push(GlPageItem::Ellipsis); }
    out.push(GlPageItem::Page(total_pages));
    out
}

/// Pajamas numbered pagination with smart ellipsis and optional compact `"Page X of Y"` mode.
pub struct GlPagination {
    id: ElementId,
    current_page: usize,
    total_pages: usize,
    compact: bool,
    sibling_count: usize,
    on_change: Option<PageChangeCb>,
}

impl GlPagination {
    pub fn new(id: impl Into<ElementId>, current_page: usize, total_pages: usize) -> Self {
        Self { id: id.into(), current_page: current_page.max(1), total_pages, compact: false, sibling_count: 1, on_change: None }
    }
    pub fn compact(mut self, compact: bool) -> Self { self.compact = compact; self }
    pub fn sibling_count(mut self, siblings: usize) -> Self { self.sibling_count = siblings; self }
    pub fn on_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let total = self.total_pages.max(1);
        let cur = self.current_page.clamp(1, total);
        let (has_prev, has_next) = (cur > 1, cur < total);

        let mut prev_btn = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "prev".into()))
            .label("Previous").icon("chevron-left").size(GlButtonSize::Small).disabled(!has_prev);
        if let (true, Some(cb)) = (has_prev, self.on_change.clone()) {
            prev_btn = prev_btn.on_click(move |_, w, cx| cb(cur - 1, w, cx));
        }
        let mut next_btn = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "next".into()))
            .label("Next").icon("chevron-right").size(GlButtonSize::Small).disabled(!has_next);
        if let (true, Some(cb)) = (has_next, self.on_change.clone()) {
            next_btn = next_btn.on_click(move |_, w, cx| cb(cur + 1, w, cx));
        }

        let mut row = div()
            .id(self.id.clone()).role(Role::Navigation)
            .flex().items_center().gap(px(SpacingScale::S2))
            .child(prev_btn.render(cx));

        if self.compact {
            row = row.child(
                div().px(px(SpacingScale::S3)).text_size(TypeScale::S200.px())
                    .text_color(t.text_subtle.hsla()).child(format!("Page {cur} of {total}")),
            );
        } else {
            for (ix, item) in compute_page_window(cur, total, self.sibling_count).into_iter().enumerate() {
                match item {
                    GlPageItem::Ellipsis => {
                        row = row.child(
                            div().px(px(SpacingScale::S2)).text_size(TypeScale::S200.px())
                                .text_color(t.text_subtle.hsla()).child("..."),
                        );
                    }
                    GlPageItem::Page(page) => {
                        let active = page == cur;
                        let pid = ElementId::NamedChild(self.id.clone().into(), format!("p-{ix}").into());
                        let mut cell = div()
                            .id(pid).min_w(px(28.0)).h(px(28.0)).px(px(SpacingScale::S2))
                            .rounded(BorderRadius::Md.px()).flex().items_center().justify_center()
                            .text_size(TypeScale::S200.px()).border_1()
                            .border_color(if active { t.btn_confirm_bg.hsla() } else { t.border_default.hsla() })
                            .bg(if active { t.btn_confirm_bg.hsla() } else { t.bg_default.hsla() })
                            .text_color(if active { t.btn_confirm_fg.hsla() } else { t.text_default.hsla() })
                            .when(active, |d| d.font_weight(FontWeightToken::Semibold.weight()))
                            .child(page.to_string());
                        if !active {
                            let cb = self.on_change.clone();
                            cell = cell.cursor_pointer().hover(move |s| s.bg(t.bg_subtle.hsla()))
                                .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(page, w, cx); });
                        }
                        row = row.child(cell);
                    }
                }
            }
        }
        row.child(next_btn.render(cx)).into_any_element()
    }
}

/// Pajamas cursor-based keyset pagination (`Previous` / `Next` controls).
pub struct GlKeysetPagination {
    id: ElementId,
    has_previous: bool,
    has_next: bool,
    prev_label: SharedString,
    next_label: SharedString,
    on_prev: Option<StepCb>,
    on_next: Option<StepCb>,
}

impl GlKeysetPagination {
    pub fn new(id: impl Into<ElementId>, has_previous: bool, has_next: bool) -> Self {
        Self {
            id: id.into(),
            has_previous,
            has_next,
            prev_label: "Previous".into(),
            next_label: "Next".into(),
            on_prev: None,
            on_next: None,
        }
    }
    pub fn labels(mut self, prev: impl Into<SharedString>, next: impl Into<SharedString>) -> Self {
        self.prev_label = prev.into();
        self.next_label = next.into();
        self
    }
    pub fn on_prev(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_prev = Some(Rc::new(f));
        self
    }
    pub fn on_next(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_next = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let mut prev = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "ks-prev".into()))
            .label(self.prev_label).icon("chevron-left").variant(GlButtonVariant::Default)
            .category(GlButtonCategory::Secondary).size(GlButtonSize::Small).disabled(!self.has_previous);
        if let (true, Some(cb)) = (self.has_previous, self.on_prev) {
            prev = prev.on_click(move |ev, w, cx| cb(ev, w, cx));
        }
        let mut next = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "ks-next".into()))
            .label(self.next_label).icon("chevron-right").variant(GlButtonVariant::Default)
            .category(GlButtonCategory::Secondary).size(GlButtonSize::Small).disabled(!self.has_next);
        if let (true, Some(cb)) = (self.has_next, self.on_next) {
            next = next.on_click(move |ev, w, cx| cb(ev, w, cx));
        }
        div()
            .id(self.id).role(Role::Navigation)
            .flex().items_center().gap(px(SpacingScale::S2))
            .child(prev.render(cx)).child(next.render(cx))
            .into_any_element()
    }
}
