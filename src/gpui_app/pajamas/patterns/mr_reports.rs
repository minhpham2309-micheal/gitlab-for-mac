//! Pajamas Merge Request Reports pattern (`MrReportWidget` & findings rows).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedChevronDownUpIcon};
use crate::gpui_app::pajamas::components::{
    GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize, GlCollapse, GlLink,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Overall status of a Merge Request Report widget (Test, Security, Code Quality, License).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MrReportStatus { #[default] Neutral, Loading, Success, Warning, Failed }

/// Single finding row rendered inside an expanded [`MrReportWidget`].
#[derive(Debug, Clone)]
pub struct MrReportFinding {
    pub severity: GlBadgeVariant,
    pub severity_label: SharedString,
    pub title: SharedString,
    pub location: Option<SharedString>,
    pub href: Option<SharedString>,
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Expandable Pajamas Merge Request Report card (`design.gitlab.com/patterns/merge-request-reports`).
pub struct MrReportWidget {
    id: ElementId,
    title: SharedString,
    summary: SharedString,
    status: MrReportStatus,
    expanded: bool,
    findings: Vec<MrReportFinding>,
    action_label: Option<SharedString>,
    on_action: Option<ClickCb>,
    on_toggle: Option<ClickCb>,
}

impl MrReportWidget {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, summary: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), title: title.into(), summary: summary.into(),
            status: MrReportStatus::Neutral, expanded: false, findings: Vec::new(),
            action_label: None, on_action: None, on_toggle: None,
        }
    }

    pub fn status(mut self, status: MrReportStatus) -> Self { self.status = status; self }
    pub fn expanded(mut self, expanded: bool) -> Self { self.expanded = expanded; self }
    pub fn findings(mut self, findings: Vec<MrReportFinding>) -> Self { self.findings = findings; self }
    pub fn action(mut self, label: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.action_label = Some(label.into()); self.on_action = Some(Rc::new(f)); self
    }
    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let status_el = match self.status {
            MrReportStatus::Loading => GlLoadingIcon::new(ElementId::NamedChild(self.id.clone().into(), "ld".into())).size(GlLoadingSize::Sm).render(cx),
            MrReportStatus::Success => GlIcon::new("status_success").size(GlIconSize::Px16).color(t.status_success_icon.hsla()).build(cx).into_any_element(),
            MrReportStatus::Warning => GlIcon::new("status_warning").size(GlIconSize::Px16).color(t.status_warning_icon.hsla()).build(cx).into_any_element(),
            MrReportStatus::Failed => GlIcon::new("status_failed").size(GlIconSize::Px16).color(t.status_danger_icon.hsla()).build(cx).into_any_element(),
            MrReportStatus::Neutral => GlIcon::new("status_neutral").size(GlIconSize::Px16).color(t.status_neutral_icon.hsla()).build(cx).into_any_element(),
        };

        let mut hdr = div().id(ElementId::NamedChild(self.id.clone().into(), "hdr".into()))
            .flex().items_center().justify_between().gap(px(SpacingScale::S3))
            .px(px(SpacingScale::S4)).py(px(SpacingScale::S3)).cursor_pointer()
            .hover(|s| s.bg(t.bg_subtle.hsla()))
            .child(
                div().flex().items_center().gap(px(SpacingScale::S3)).flex_1().min_w_0()
                    .child(status_el)
                    .child(
                        div().flex().flex_col().gap(px(2.0)).min_w_0()
                            .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(self.title))
                            .child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(self.summary)),
                    ),
            );

        let mut right = div().flex().items_center().gap(px(SpacingScale::S2));
        if let Some(lbl) = self.action_label {
            let mut btn = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "act".into()))
                .label(lbl).category(GlButtonCategory::Secondary).size(GlButtonSize::Small);
            if let Some(cb) = self.on_action { btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }
            right = right.child(btn.render(cx));
        }
        right = right.child(
            GlAnimatedChevronDownUpIcon::new(
                AnimatedIconProps::new(ElementId::NamedChild(self.id.clone().into(), "chv".into()), self.expanded)
                    .size(GlIconSize::Px14).color(t.icon_subtle.hsla()),
            ).render(window, cx),
        );
        hdr = hdr.child(right);
        if let Some(cb) = self.on_toggle { hdr = hdr.on_click(move |ev, w, cx| cb(ev, w, cx)); }

        let mut body = div().flex().flex_col().border_t_1().border_color(t.border_subtle.hsla()).bg(t.bg_subtle.hsla());
        if self.findings.is_empty() {
            body = body.child(div().px(px(SpacingScale::S4)).py(px(SpacingScale::S3)).text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child("No findings reported."));
        } else {
            for (ix, f) in self.findings.into_iter().enumerate() {
                let mut row = div().px(px(SpacingScale::S4)).py(px(SpacingScale::S2)).flex().items_center().gap(px(SpacingScale::S2)).text_size(TypeScale::S200.px());
                if ix > 0 { row = row.border_t_1().border_color(t.border_subtle.hsla()); }
                row = row.child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), format!("sev-{ix}").into())).label(f.severity_label).variant(f.severity).render(cx));
                if let Some(url) = f.href {
                    row = row.child(GlLink::new(ElementId::NamedChild(self.id.clone().into(), format!("lnk-{ix}").into()), f.title).href(url).render(cx));
                } else {
                    row = row.child(div().flex_1().text_color(t.text_default.hsla()).child(f.title));
                }
                if let Some(loc) = f.location {
                    row = row.child(div().font_family("GitLab Mono").text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(loc));
                }
                body = body.child(row);
            }
        }

        div().id(self.id.clone()).w_full().rounded(BorderRadius::Lg.px()).border_1()
            .border_color(t.border_default.hsla()).bg(t.bg_default.hsla()).overflow_hidden()
            .child(hdr)
            .child(GlCollapse::new(ElementId::NamedChild(self.id.into(), "col".into()), self.expanded, body).render(window, cx))
            .into_any_element()
    }
}
