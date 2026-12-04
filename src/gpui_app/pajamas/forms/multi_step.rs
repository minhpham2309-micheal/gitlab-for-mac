//! Pajamas `GlMultiStepFormTemplate` wrapping `gpui_kit::component::stepper::Stepper` with
//! step-level validation gating and `200ms OutCubic` step transition.

use std::rc::Rc;

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    component::stepper::{Stepper, StepperItem},
    div, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{GlButton, GlButtonCategory, GlButtonVariant};
use crate::gpui_app::pajamas::foundations::{FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type StepCb = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type ActionCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Single step descriptor in [`GlMultiStepFormTemplate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlMultiStepItem {
    pub id: SharedString,
    pub title: SharedString,
    pub can_advance: bool,
}

impl GlMultiStepItem {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self { id: id.into(), title: title.into(), can_advance: true }
    }
    pub fn can_advance(mut self, ok: bool) -> Self { self.can_advance = ok; self }
}

/// Pajamas guided multi-step form template (`Step X of Y`, stepper bar, gated Back/Next/Submit).
pub struct GlMultiStepFormTemplate {
    id: ElementId,
    steps: Vec<GlMultiStepItem>,
    current_step: usize,
    primary_label: SharedString,
    cancel_label: Option<SharedString>,
    body: Option<AnyElement>,
    motion_ctx: MotionContext,
    on_step_change: Option<StepCb>,
    on_submit: Option<ActionCb>,
    on_cancel: Option<ActionCb>,
}

impl GlMultiStepFormTemplate {
    pub fn new(id: impl Into<ElementId>, steps: Vec<GlMultiStepItem>, current_step: usize) -> Self {
        Self {
            id: id.into(), steps, current_step, primary_label: "Submit".into(),
            cancel_label: Some("Cancel".into()), body: None, motion_ctx: MotionContext::default(),
            on_step_change: None, on_submit: None, on_cancel: None,
        }
    }
    pub fn primary_label(mut self, label: impl Into<SharedString>) -> Self { self.primary_label = label.into(); self }
    pub fn cancel_label(mut self, label: Option<SharedString>) -> Self { self.cancel_label = label; self }
    pub fn body(mut self, el: impl IntoElement) -> Self { self.body = Some(el.into_any_element()); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext { reduce_motion_override: r }; self
    }
    pub fn on_step_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_step_change = Some(Rc::new(f)); self
    }
    pub fn on_submit(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f)); self
    }
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let total = self.steps.len().max(1);
        let cur = self.current_step.min(total - 1);
        let current_item = self.steps.get(cur);
        let title = current_item.map(|s| s.title.clone()).unwrap_or_default();
        let can_advance = current_item.map(|s| s.can_advance).unwrap_or(true);
        let is_first = cur == 0;
        let is_last = cur + 1 >= total;

        let mut stepper = Stepper::new(ElementId::NamedChild(self.id.clone().into(), "stepper".into()))
            .selected_index(cur);
        for item in &self.steps {
            stepper = stepper.item(StepperItem::new().child(item.title.clone()));
        }

        // Subtle 200ms OutCubic opacity transition keyed per step index.
        let step_anim_id = ElementId::NamedChild(self.id.clone().into(), format!("step-fade-{cur}").into());
        let fade = if self.motion_ctx.is_reduced(cx) {
            1.0
        } else {
            let pol = Transition::new(DurationToken::Medium.duration())
                .easing(PajamasEasing::OutCubic.to_gpui_easing())
                .reduced_motion(ReducedMotion::Finish);
            transition(step_anim_id, 1.0_f32, pol, window, cx)
        };

        let mut footer = div()
            .pt(px(SpacingScale::S4)).border_t_1().border_color(t.border_subtle.hsla())
            .flex().items_center().justify_between().gap(px(SpacingScale::S3));

        let mut left_actions = div().flex().items_center().gap(px(SpacingScale::S2));
        if !is_first {
            let cb = self.on_step_change.clone();
            left_actions = left_actions.child(
                GlButton::new(ElementId::NamedChild(self.id.clone().into(), "back".into()))
                    .label("Back").category(GlButtonCategory::Secondary)
                    .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(cur - 1, w, cx); })
                    .render(cx),
            );
        }
        if let Some(cancel) = self.cancel_label {
            let cb = self.on_cancel;
            left_actions = left_actions.child(
                GlButton::new(ElementId::NamedChild(self.id.clone().into(), "cancel".into()))
                    .label(cancel).category(GlButtonCategory::Tertiary)
                    .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(w, cx); })
                    .render(cx),
            );
        }

        let right_action = if is_last {
            let cb = self.on_submit;
            GlButton::new(ElementId::NamedChild(self.id.clone().into(), "submit".into()))
                .label(self.primary_label).variant(GlButtonVariant::Confirm)
                .category(GlButtonCategory::Primary).disabled(!can_advance)
                .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(w, cx); })
                .render(cx)
        } else {
            let cb = self.on_step_change;
            GlButton::new(ElementId::NamedChild(self.id.clone().into(), "next".into()))
                .label("Next").variant(GlButtonVariant::Confirm)
                .category(GlButtonCategory::Primary).disabled(!can_advance)
                .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(cur + 1, w, cx); })
                .render(cx)
        };
        footer = footer.child(left_actions).child(right_action);

        let mut wrap = div()
            .id(self.id).w_full().flex().flex_col().gap(px(SpacingScale::S4))
            .child(
                div().flex().flex_col().gap(px(SpacingScale::S1))
                    .child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())
                        .child(format!("Step {} of {total}", cur + 1)))
                    .child(div().text_size(TypeScale::S600.px()).font_weight(FontWeightToken::Bold.weight())
                        .text_color(t.text_heading.hsla()).child(title)),
            )
            .child(stepper);

        if let Some(body) = self.body {
            wrap = wrap.child(div().opacity(fade.clamp(0.25, 1.0)).child(body));
        }
        wrap.child(footer).into_any_element()
    }
}
