//! Pajamas `GlAccordion` & `GlAccordionItem` (single/multi expand, `GlAnimatedChevronRightDownIcon`).

use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedChevronRightDownIcon};
use crate::gpui_app::pajamas::foundations::{
    FontWeightToken, GlIconSize, HeadingLevel, SpacingScale,
};
use crate::gpui_app::pajamas::motion::MotionContext;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::collapse::GlCollapse;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlAccordionMode { #[default] Single, Multi }

/// Pure expand/collapse state for [`GlAccordion`] supporting single & multi modes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GlAccordionState {
    pub mode: GlAccordionMode,
    pub open_ids: BTreeSet<String>,
}

impl GlAccordionState {
    pub fn new(mode: GlAccordionMode) -> Self { Self { mode, open_ids: BTreeSet::new() } }

    pub fn is_open(&self, id: &str) -> bool { self.open_ids.contains(id) }

    pub fn toggle(&mut self, id: &str) -> bool {
        if self.open_ids.remove(id) {
            return false;
        }
        if self.mode == GlAccordionMode::Single {
            self.open_ids.clear();
        }
        self.open_ids.insert(id.to_string());
        true
    }
}

type ToggleCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Single expandable section inside [`GlAccordion`].
pub struct GlAccordionItem {
    id: ElementId,
    title: SharedString,
    expanded: bool,
    header_level: HeadingLevel,
    motion_ctx: MotionContext,
    body: AnyElement,
    on_toggle: Option<ToggleCb>,
}

impl GlAccordionItem {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        expanded: bool,
        body: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            expanded,
            header_level: HeadingLevel::H4,
            motion_ctx: MotionContext::system(),
            body: body.into_any_element(),
            on_toggle: None,
        }
    }

    pub fn header_level(mut self, level: HeadingLevel) -> Self { self.header_level = level; self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }
    pub fn on_toggle(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let hdr_id = ElementId::NamedChild(self.id.clone().into(), "hdr".into());
        let icon_id = ElementId::NamedChild(self.id.clone().into(), "chev".into());
        let body_id = ElementId::NamedChild(self.id.clone().into(), "body".into());

        let chevron = GlAnimatedChevronRightDownIcon::new(
            AnimatedIconProps::new(icon_id, self.expanded)
                .size(GlIconSize::Px16)
                .reduce_motion_override(self.motion_ctx.reduce_motion_override),
        )
        .render(window, cx);

        let mut header = div()
            .id(hdr_id)
            .w_full()
            .py(px(SpacingScale::S3))
            .px(px(SpacingScale::S2))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(SpacingScale::S2))
            .text_size(self.header_level.font_size())
            .font_weight(FontWeightToken::Semibold.weight())
            .text_color(t.text_default.hsla())
            .hover(|s| s.text_color(t.text_link.hsla()))
            .child(chevron)
            .child(self.title);

        if let Some(cb) = self.on_toggle {
            header = header.on_click(move |_, w, cx| cb(w, cx));
        }

        let body_wrap = div().pl(px(SpacingScale::S6)).pb(px(SpacingScale::S3)).child(self.body);
        let collapse = GlCollapse::new(body_id, self.expanded, body_wrap)
            .reduce_motion_override(self.motion_ctx.reduce_motion_override)
            .render(window, cx);

        div()
            .id(self.id)
            .w_full()
            .border_b_1()
            .border_color(t.border_subtle.hsla())
            .flex()
            .flex_col()
            .child(header)
            .child(collapse)
            .into_any_element()
    }
}

/// Pajamas accordion container rendering a stack of [`GlAccordionItem`] entries.
pub struct GlAccordion {
    items: Vec<GlAccordionItem>,
}

impl GlAccordion {
    pub fn new(items: Vec<GlAccordionItem>) -> Self { Self { items } }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let mut col = div().w_full().flex().flex_col();
        for item in self.items {
            col = col.child(item.render(window, cx));
        }
        col.into_any_element()
    }
}
