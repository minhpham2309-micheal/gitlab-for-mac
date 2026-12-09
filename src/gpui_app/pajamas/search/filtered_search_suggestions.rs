//! Pajamas `GlFilteredSearchSuggestion` and scrollable `240×312px` `GlFilteredSearchSuggestionList`.

use std::rc::Rc;

use gpui_kit::{
    div, prelude::FluentBuilder as _, px, AnyElement, App, ElementId, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{GlAvatar, GlAvatarSize};
use crate::gpui_app::pajamas::dropdowns::GlDropdownColors;
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type PickCb = Rc<dyn Fn(&GlFilteredSearchSuggestion, &mut Window, &mut App)>;
type DismissCb = Rc<dyn Fn(&mut Window, &mut App)>;
type OutDismissCb = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// Single autocomplete suggestion rendered in [`GlFilteredSearchSuggestionList`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlFilteredSearchSuggestion {
    pub value: SharedString,
    pub title: SharedString,
    pub secondary: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub avatar_label: Option<SharedString>,
}

impl GlFilteredSearchSuggestion {
    pub fn new(value: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self { value: value.into(), title: title.into(), secondary: None, icon: None, avatar_label: None }
    }
    pub fn secondary(mut self, s: impl Into<SharedString>) -> Self { self.secondary = Some(s.into()); self }
    pub fn icon(mut self, ic: impl Into<SharedString>) -> Self { self.icon = Some(ic.into()); self }
    pub fn avatar_label(mut self, av: impl Into<SharedString>) -> Self { self.avatar_label = Some(av.into()); self }
}

/// Floating `240×312px` scrollable suggestion menu for `GlFilteredSearch`.
pub struct GlFilteredSearchSuggestionList {
    id: ElementId,
    header: Option<SharedString>,
    items: Vec<GlFilteredSearchSuggestion>,
    highlighted: usize,
    on_pick: Option<PickCb>,
    on_dismiss: Option<DismissCb>,
    on_mouse_down_out: Option<OutDismissCb>,
}

impl GlFilteredSearchSuggestionList {
    pub fn new(id: impl Into<ElementId>, items: Vec<GlFilteredSearchSuggestion>) -> Self {
        Self { id: id.into(), header: None, items, highlighted: 0, on_pick: None, on_dismiss: None, on_mouse_down_out: None }
    }
    pub fn header(mut self, h: impl Into<SharedString>) -> Self { self.header = Some(h.into()); self }
    pub fn highlighted(mut self, ix: usize) -> Self { self.highlighted = ix; self }
    pub fn on_pick(mut self, f: impl Fn(&GlFilteredSearchSuggestion, &mut Window, &mut App) + 'static) -> Self { self.on_pick = Some(Rc::new(f)); self }
    pub fn on_dismiss(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self { self.on_dismiss = Some(Rc::new(f)); self }
    pub fn on_mouse_down_out_guarded(mut self, f: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_mouse_down_out = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &mut App) -> AnyElement {
        if self.items.is_empty() { return div().into_any_element(); }
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let dd = GlDropdownColors::resolve(dark);
        let on_dismiss = self.on_dismiss;
        let on_dismiss_out = on_dismiss.clone();
        let out_guarded = self.on_mouse_down_out;

        let mut panel = div()
            .id(self.id.clone())
            .min_w(px(240.0)).max_w(px(360.0)).max_h(px(312.0)).overflow_y_scroll()
            .py(px(SpacingScale::S2)).rounded(BorderRadius::Lg.px()).bg(dd.bg)
            .shadow(ShadowLevel::Md.box_shadows(dark)).flex().flex_col().occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(move |ev: &MouseDownEvent, w, cx| {
                if let Some(cb) = &out_guarded { cb(ev, w, cx); }
                else if let Some(cb) = &on_dismiss_out { cb(w, cx); }
            })
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                    if let Some(cb) = &on_dismiss { cb(w, cx); }
                    cx.stop_propagation();
                }
            });

        if let Some(hdr) = self.header {
            panel = panel.child(
                div().px(px(SpacingScale::S4)).py(px(SpacingScale::S2))
                    .text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Bold.weight())
                    .text_color(dd.header_text).child(hdr),
            );
        }

        for (ix, item) in self.items.into_iter().enumerate() {
            let active = ix == self.highlighted;
            let sid = ElementId::NamedChild(self.id.clone().into(), format!("sg-{ix}").into());
            let hover_bg = if active { dd.selected_hover_bg } else { dd.item_hover_bg };
            let mut row = div()
                .id(sid).mx(px(SpacingScale::S1)).px(px(SpacingScale::S4)).py(px(SpacingScale::S3))
                .rounded(BorderRadius::Md.px()).flex().items_center().justify_between().gap(px(SpacingScale::S2))
                .cursor_pointer().text_size(TypeScale::S300.px()).text_color(dd.item_text)
                .when(active, |d| d.bg(dd.selected_bg))
                .hover(move |s| s.bg(hover_bg));

            let mut left = div().flex().items_center().gap(px(SpacingScale::S2)).min_w_0();
            if let Some(av) = &item.avatar_label {
                left = left.child(GlAvatar::new(av.clone()).size(GlAvatarSize::Px16).render(None, cx));
            } else if let Some(ic) = &item.icon {
                left = left.child(GlIcon::new(ic.clone()).size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx));
            }
            row = row.child(left.child(item.title.clone()));
            if let Some(sec) = &item.secondary {
                row = row.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(sec.clone()));
            }
            if let Some(cb) = self.on_pick.clone() {
                let picked = item;
                row = row.on_click(move |_, w, cx| cb(&picked, w, cx));
            }
            panel = panel.child(row);
        }
        panel.into_any_element()
    }
}
