//! Pajamas `GlDashboardPanel` (header, info popover, actions dropdown, loading/error states).

use gpui_kit::{
    div, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{
    GlAlert, GlAlertVariant, GlPopover,
};
use crate::gpui_app::pajamas::dropdowns::{
    GlDisclosureDropdown, GlDisclosureDropdownGroup, GlDisclosureDropdownItem,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::GlSkeletonLoader;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Visual state of a [`GlDashboardPanel`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GlDashboardPanelState {
    #[default]
    Ready,
    Loading,
    Warning(SharedString),
    Error(SharedString),
}

/// Pajamas dashboard panel frame wrapping charts, KPIs, or tables with header chrome.
pub struct GlDashboardPanel {
    id: ElementId,
    title: SharedString,
    subtitle: Option<SharedString>,
    info_text: Option<SharedString>,
    actions: Vec<GlDisclosureDropdownItem>,
    actions_open: bool,
    state: GlDashboardPanelState,
    body: Option<AnyElement>,
}

impl GlDashboardPanel {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), title: title.into(), subtitle: None, info_text: None,
            actions: Vec::new(), actions_open: false, state: GlDashboardPanelState::Ready, body: None,
        }
    }
    pub fn subtitle(mut self, s: impl Into<SharedString>) -> Self { self.subtitle = Some(s.into()); self }
    pub fn info_text(mut self, info: impl Into<SharedString>) -> Self { self.info_text = Some(info.into()); self }
    pub fn actions(mut self, items: Vec<GlDisclosureDropdownItem>) -> Self { self.actions = items; self }
    pub fn state(mut self, st: GlDashboardPanelState) -> Self { self.state = st; self }
    pub fn body(mut self, el: impl IntoElement) -> Self { self.body = Some(el.into_any_element()); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let border_col = match self.state {
            GlDashboardPanelState::Error(_) => t.status_danger_icon.hsla(),
            GlDashboardPanelState::Warning(_) => t.status_warning_icon.hsla(),
            _ => t.border_default.hsla(),
        };

        let mut title_row = div().flex().items_center().gap(px(SpacingScale::S2))
            .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight())
                .text_color(t.text_heading.hsla()).child(self.title));
        if let Some(info) = self.info_text {
            title_row = title_row.child(
                GlPopover::new(ElementId::NamedChild(self.id.clone().into(), "info".into()))
                    .title("Panel info")
                    .trigger(GlIcon::new("information-o").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
                    .content(move |_, _, _| div().child(info.clone()))
                    .render(cx),
            );
        }

        let mut left = div().flex().flex_col().gap(px(2.0)).child(title_row);
        if let Some(sub) = self.subtitle {
            left = left.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(sub));
        }

        let mut header = div().w_full().flex().items_start().justify_between().gap(px(SpacingScale::S3)).child(left);
        if !self.actions.is_empty() {
            let open_id = ElementId::NamedChild(self.id.clone().into(), "act-open".into());
            let open_st = window.use_keyed_state(open_id, cx, |_, _| self.actions_open);
            let is_open = *open_st.read(cx);
            header = header.child(
                GlDisclosureDropdown::new(ElementId::NamedChild(self.id.clone().into(), "act".into()), is_open, "Actions")
                    .group(GlDisclosureDropdownGroup::new(self.actions))
                    .on_open_change(move |n, _, cx| open_st.update(cx, |o, cx| { *o = n; cx.notify(); }))
                    .render(window, cx),
            );
        }

        let content: AnyElement = match self.state {
            GlDashboardPanelState::Loading => GlSkeletonLoader::new(ElementId::NamedChild(self.id.clone().into(), "sk".into()))
                .lines(4).render(cx),
            GlDashboardPanelState::Error(msg) => GlAlert::new(ElementId::NamedChild(self.id.clone().into(), "err".into()), msg)
                .variant(GlAlertVariant::Danger).render(window, cx),
            GlDashboardPanelState::Warning(msg) => GlAlert::new(ElementId::NamedChild(self.id.clone().into(), "wrn".into()), msg)
                .variant(GlAlertVariant::Warning).render(window, cx),
            GlDashboardPanelState::Ready => self.body.unwrap_or_else(|| div().into_any_element()),
        };

        div()
            .id(self.id).size_full().p(px(SpacingScale::S4)).rounded(BorderRadius::Lg.px())
            .bg(t.bg_default.hsla()).border_1().border_color(border_col)
            .shadow(ShadowLevel::Sm.box_shadows(dark))
            .flex().flex_col().gap(px(SpacingScale::S3))
            .child(header)
            .child(div().flex_1().min_h_0().child(content))
            .into_any_element()
    }
}
