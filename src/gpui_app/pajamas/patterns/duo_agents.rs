//! GitLab Duo Agents & Flows (`DuoFlowCard`) and AI-Human Interaction attribution banner.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{
    GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// AI-human interaction disclaimer banner + sparkle attribution badge.
pub struct DuoAiDisclaimerBanner { id: ElementId, message: SharedString, status_note: Option<SharedString> }

impl DuoAiDisclaimerBanner {
    pub fn new(id: impl Into<ElementId>, message: impl Into<SharedString>) -> Self {
        Self { id: id.into(), message: message.into(), status_note: None }
    }
    pub fn status_note(mut self, note: impl Into<SharedString>) -> Self { self.status_note = Some(note.into()); self }
    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut col = div().flex().flex_col().gap(px(2.0)).flex_1()
            .child(div().text_size(TypeScale::S200.px()).text_color(t.status_brand_text.hsla()).child(self.message));
        if let Some(note) = self.status_note {
            col = col.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(note));
        }
        div().w_full().px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).rounded(BorderRadius::Md.px())
            .bg(t.status_brand_bg.hsla()).border_1().border_color(t.border_subtle.hsla())
            .flex().items_center().gap(px(SpacingScale::S2))
            .child(GlBadge::new(self.id).label("AI-generated").icon("tanuki-ai").variant(GlBadgeVariant::Tier).render(cx))
            .child(col).into_any_element()
    }
}

/// Execution state for one step inside [`DuoFlowCard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DuoFlowStepStatus { Pending, Running, Approved, Rejected, Failed }

/// One step in a GitLab Duo Agent workflow timeline.
#[derive(Debug, Clone)]
pub struct DuoFlowStep { pub title: SharedString, pub detail: Option<SharedString>, pub status: DuoFlowStepStatus }

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Multi-step GitLab Duo Agent flow card with human-in-the-loop Approve / Reject controls.
pub struct DuoFlowCard {
    id: ElementId,
    title: SharedString,
    steps: Vec<DuoFlowStep>,
    awaiting_approval: bool,
    on_approve: Option<ClickCb>,
    on_reject: Option<ClickCb>,
}

impl DuoFlowCard {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, steps: Vec<DuoFlowStep>) -> Self {
        Self { id: id.into(), title: title.into(), steps, awaiting_approval: false, on_approve: None, on_reject: None }
    }
    pub fn awaiting_approval(mut self, awaiting: bool) -> Self { self.awaiting_approval = awaiting; self }
    pub fn on_approve(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_approve = Some(Rc::new(f)); self }
    pub fn on_reject(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_reject = Some(Rc::new(f)); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut timeline = div().flex().flex_col().gap(px(SpacingScale::S2));
        for (ix, step) in self.steps.into_iter().enumerate() {
            let ico = match step.status {
                DuoFlowStepStatus::Pending => GlIcon::new("status_pending").size(GlIconSize::Px14).color(t.status_neutral_icon.hsla()).build(cx).into_any_element(),
                DuoFlowStepStatus::Running => GlLoadingIcon::new(ElementId::NamedChild(self.id.clone().into(), format!("st-{ix}").into())).size(GlLoadingSize::Sm).render(cx),
                DuoFlowStepStatus::Approved => GlIcon::new("status_success").size(GlIconSize::Px14).color(t.status_success_icon.hsla()).build(cx).into_any_element(),
                DuoFlowStepStatus::Rejected => GlIcon::new("status_canceled").size(GlIconSize::Px14).color(t.status_warning_icon.hsla()).build(cx).into_any_element(),
                DuoFlowStepStatus::Failed => GlIcon::new("status_failed").size(GlIconSize::Px14).color(t.status_danger_icon.hsla()).build(cx).into_any_element(),
            };
            let mut info = div().flex().flex_col().gap(px(2.0)).flex_1()
                .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_default.hsla()).child(step.title));
            if let Some(d) = step.detail {
                info = info.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(d));
            }
            timeline = timeline.child(div().flex().items_start().gap(px(SpacingScale::S2)).child(ico).child(info));
        }

        let mut card = div().w_full().p(px(SpacingScale::S4)).rounded(BorderRadius::Lg.px()).border_1()
            .border_color(t.border_default.hsla()).bg(t.bg_default.hsla()).flex().flex_col().gap(px(SpacingScale::S3))
            .child(div().flex().items_center().justify_between().gap(px(SpacingScale::S2))
                .child(div().text_size(TypeScale::S400.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(self.title))
                .child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), "bdg".into())).label("Duo Flow").icon("tanuki-ai").variant(GlBadgeVariant::Tier).render(cx)))
            .child(timeline);

        if self.awaiting_approval {
            let mut ok = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "ok".into()))
                .label("Approve step").variant(GlButtonVariant::Confirm).size(GlButtonSize::Small);
            let mut rej = GlButton::new(ElementId::NamedChild(self.id.into(), "rej".into()))
                .label("Reject").variant(GlButtonVariant::Danger).category(GlButtonCategory::Secondary).size(GlButtonSize::Small);
            if let Some(cb) = self.on_approve { ok = ok.on_click(move |ev, w, cx| cb(ev, w, cx)); }
            if let Some(cb) = self.on_reject { rej = rej.on_click(move |ev, w, cx| cb(ev, w, cx)); }
            card = card.child(div().pt(px(SpacingScale::S2)).border_t_1().border_color(t.border_subtle.hsla())
                .flex().items_center().justify_end().gap(px(SpacingScale::S2)).child(rej.render(cx)).child(ok.render(cx)));
        }
        card.into_any_element()
    }
}
