//! Pajamas `GlFilteredSearchToken`, `GlFilteredSearchTokenSegment`, and `GlFilteredSearchTerm`:
//! `24px` chip height, `4px` radius, `2px` segment gap, `py:4 px:8`, hover tokens, and
//! compact transparent close button inside the `data` segment.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _};

type RemoveCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Single segment inside [`GlFilteredSearchToken`] (`type`, `operator`, or `data`).
pub struct GlFilteredSearchTokenSegment {
    text: SharedString,
    bg_key: &'static str,
    hover_key: &'static str,
    round_left: bool,
}

impl GlFilteredSearchTokenSegment {
    pub fn new(text: impl Into<SharedString>, emphasized: bool) -> Self {
        let (bg_key, hover_key, round_left) = if emphasized {
            (
                k::FILTERED_SEARCH_TOKEN_OPERATOR_BACKGROUND_COLOR_DEFAULT,
                k::FILTERED_SEARCH_TOKEN_OPERATOR_BACKGROUND_COLOR_HOVER,
                false,
            )
        } else {
            (
                k::FILTERED_SEARCH_TOKEN_TYPE_BACKGROUND_COLOR_DEFAULT,
                k::FILTERED_SEARCH_TOKEN_TYPE_BACKGROUND_COLOR_HOVER,
                true,
            )
        };
        Self { text: text.into(), bg_key, hover_key, round_left }
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let bg = require_token_color(self.bg_key, dark);
        let hover_bg = require_token_color(self.hover_key, dark);
        let mut seg = div()
            .h(px(24.0)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
            .flex().items_center().flex_shrink_0().bg(bg)
            .hover(move |s| s.bg(hover_bg))
            .text_size(TypeScale::S100.px()).text_color(t.text_default.hsla())
            .child(self.text);
        if self.round_left { seg = seg.rounded_l(BorderRadius::Md.px()); }
        seg.into_any_element()
    }
}

/// Three-segment filter token (`24px` height, `4px` radius, `2px` gap, transparent close inside `data`).
pub struct GlFilteredSearchToken {
    id: ElementId,
    data: super::filtered_search_model::GlFilteredSearchTokenData,
    on_remove: Option<RemoveCb>,
}

impl GlFilteredSearchToken {
    pub fn new(id: impl Into<ElementId>, data: super::filtered_search_model::GlFilteredSearchTokenData) -> Self {
        Self { id: id.into(), data, on_remove: None }
    }
    pub fn on_remove(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let data_bg = require_token_color(k::FILTERED_SEARCH_TOKEN_DATA_BACKGROUND_COLOR_DEFAULT, dark);
        let data_hover = require_token_color(k::FILTERED_SEARCH_TOKEN_DATA_BACKGROUND_COLOR_HOVER, dark);
        let mut data_seg = div()
            .h(px(24.0)).pl(px(SpacingScale::S3)).pr(px(SpacingScale::S2)).py(px(SpacingScale::S2))
            .rounded_r(BorderRadius::Md.px()).flex().items_center().gap(px(SpacingScale::S1))
            .flex_shrink_0().bg(data_bg).hover(move |s| s.bg(data_hover))
            .text_size(TypeScale::S100.px()).text_color(t.text_default.hsla())
            .child(self.data.value);
        if let Some(cb) = self.on_remove {
            let cid = ElementId::NamedChild(self.id.clone().into(), "rm".into());
            data_seg = data_seg.child(
                div()
                    .id(cid).role(Role::Button).aria_label("Remove filter")
                    .size(px(16.0)).rounded(BorderRadius::Md.px())
                    .flex().items_center().justify_center().cursor_pointer()
                    .hover(move |s| s.bg(t.bg_strong.hsla()))
                    .on_click(move |e, w, cx| {
                        cx.stop_propagation();
                        cb(e, w, cx);
                    })
                    .child(GlIcon::new("close").size(GlIconSize::Px12).color(t.text_default.hsla()).build(cx))
                    .test_support(),
            );
        }

        div()
            .id(self.id)
            .h(px(24.0))
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(SpacingScale::S1))
            .rounded(BorderRadius::Md.px())
            .child(GlFilteredSearchTokenSegment::new(self.data.key, false).render(cx))
            .child(GlFilteredSearchTokenSegment::new(self.data.operator.symbol(), true).render(cx))
            .child(data_seg)
            .into_any_element()
    }
}

/// Free-text search term pill inside [`super::GlFilteredSearch`].
pub struct GlFilteredSearchTerm { pub text: SharedString }

impl GlFilteredSearchTerm {
    pub fn new(text: impl Into<SharedString>) -> Self { Self { text: text.into() } }
    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        div()
            .h(px(24.0)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).flex().items_center()
            .flex_shrink_0().rounded(BorderRadius::Md.px()).bg(t.bg_subtle.hsla())
            .text_size(TypeScale::S100.px()).text_color(t.text_default.hsla()).child(self.text)
            .into_any_element()
    }
}
