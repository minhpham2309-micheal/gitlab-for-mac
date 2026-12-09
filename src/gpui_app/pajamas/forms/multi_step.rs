//! Pajamas `GlMultiStepFormTemplate`: centered `640px` layout, H1 heading above
//! `"Step X of Y"`, `200ms OutCubic` transition, and always-enabled primary action.

use std::rc::Rc;

use gpui_kit::{
    div, px, Animation, AnimationExt as _, AnyElement, App, ElementId, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{GlButton, GlButtonCategory, GlButtonVariant};
use crate::gpui_app::pajamas::foundations::{apply_heading, HeadingLevel, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type StepCb = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type ActionCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Single step descriptor in [`GlMultiStepFormTemplate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlMultiStepItem {
    pub id: SharedString,
    pub title: SharedString,
    /// Retained for API compatibility; Pajamas never disables Next/Submit for incomplete validation.
    pub can_advance: bool,
}

impl GlMultiStepItem {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self { id: id.into(), title: title.into(), can_advance: true }
    }
    pub fn can_advance(mut self, ok: bool) -> Self { self.can_advance = ok; self }
}

/// Pajamas guided multi-step form template (`max-w: 640px`, H1 above `Step X of Y`, centered footer).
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
            id: id.into(),
            steps,
            current_step,
            primary_label: "Submit".into(),
            cancel_label: Some("Cancel".into()),
            body: None,
            motion_ctx: MotionContext::default(),
            on_step_change: None,
            on_submit: None,
            on_cancel: None,
        }
    }
    pub fn primary_label(mut self, label: impl Into<SharedString>) -> Self { self.primary_label = label.into(); self }
    pub fn cancel_label(mut self, label: Option<SharedString>) -> Self { self.cancel_label = label; self }
    pub fn body(mut self, el: impl IntoElement) -> Self { self.body = Some(el.into_any_element()); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext { reduce_motion_override: r };
        self
    }
    pub fn on_step_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_step_change = Some(Rc::new(f));
        self
    }
    pub fn on_submit(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }

    pub fn render(self, _window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let total = self.steps.len().max(1);
        let cur = self.current_step.min(total - 1);
        let title = self.steps.get(cur).map(|s| s.title.clone()).unwrap_or_default();
        let is_first = cur == 0;
        let is_last = cur + 1 >= total;
        let reduced = self.motion_ctx.is_reduced(cx);
        let step_anim_id = ElementId::NamedChild(self.id.clone().into(), format!("step-fade-{cur}").into());

        let mut footer = div()
            .pt(px(SpacingScale::S5))
            .border_t_1()
            .border_color(t.border_subtle.hsla())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(SpacingScale::S3));

        if !is_first {
            let cb = self.on_step_change.clone();
            footer = footer.child(
                GlButton::new(ElementId::NamedChild(self.id.clone().into(), "back".into()))
                    .label("Back")
                    .category(GlButtonCategory::Secondary)
                    .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(cur - 1, w, cx); })
                    .render(cx),
            );
        }

        // Pajamas patterns/forms.md: never disable Next/Submit for incomplete validation.
        let primary_action = if is_last {
            let cb = self.on_submit;
            GlButton::new(ElementId::NamedChild(self.id.clone().into(), "submit".into()))
                .label(self.primary_label)
                .variant(GlButtonVariant::Confirm)
                .category(GlButtonCategory::Primary)
                .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(w, cx); })
                .render(cx)
        } else {
            let cb = self.on_step_change;
            GlButton::new(ElementId::NamedChild(self.id.clone().into(), "next".into()))
                .label("Next")
                .variant(GlButtonVariant::Confirm)
                .category(GlButtonCategory::Primary)
                .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(cur + 1, w, cx); })
                .render(cx)
        };
        footer = footer.child(primary_action);

        if let Some(cancel) = self.cancel_label {
            let cb = self.on_cancel;
            footer = footer.child(
                GlButton::new(ElementId::NamedChild(self.id.clone().into(), "cancel".into()))
                    .label(cancel)
                    .category(GlButtonCategory::Tertiary)
                    .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(w, cx); })
                    .render(cx),
            );
        }

        let heading = apply_heading(div().text_color(t.text_heading.hsla()), HeadingLevel::H1)
            .child(title);
        let mut wrap = div()
            .id(self.id)
            .w_full()
            .max_w(px(640.0))
            .mx_auto()
            .flex()
            .flex_col()
            .gap(px(SpacingScale::S5))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(SpacingScale::S2))
                    .child(heading)
                    .child(
                        div()
                            .text_size(TypeScale::S300.px())
                            .text_color(t.text_subtle.hsla())
                            .child(format!("Step {} of {total}", cur + 1)),
                    ),
            );

        if let Some(body) = self.body {
            if reduced {
                wrap = wrap.child(body);
            } else {
                wrap = wrap.child(div().child(body).with_animation(
                    step_anim_id,
                    Animation::new(DurationToken::Medium.duration())
                        .with_easing(|t| PajamasEasing::OutCubic.sample(t)),
                    |el, delta| el.opacity(0.25 + 0.75 * delta),
                ));
            }
        }
        wrap.child(footer).into_any_element()
    }
}
