//! Pajamas `GlFormGroup`, `GlFormInputGroup`, and `GlInputGroupText`.

use gpui_kit::{
    div, px, AnyElement, App, Div, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::{FormControlColors, ValidationState};

fn text_row(text: SharedString, color: Hsla) -> Div {
    div().text_size(TypeScale::S300.px()).text_color(color).child(text)
}

/// Layout orientation for [`GlFormGroup`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlFormGroupLayout { #[default] Vertical, Horizontal }

/// Pajamas form field wrapper with `14px` label, `(optional)`, description, help, and feedback.
pub struct GlFormGroup {
    id: ElementId,
    label: SharedString,
    optional: bool,
    label_description: Option<SharedString>,
    help_text: Option<SharedString>,
    feedback: Option<SharedString>,
    validation: ValidationState,
    layout: GlFormGroupLayout,
    control: Option<AnyElement>,
}

impl GlFormGroup {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), label: label.into(), optional: false, label_description: None,
            help_text: None, feedback: None, validation: ValidationState::Neutral,
            layout: GlFormGroupLayout::Vertical, control: None,
        }
    }
    pub fn optional(mut self, opt: bool) -> Self { self.optional = opt; self }
    pub fn label_description(mut self, desc: impl Into<SharedString>) -> Self {
        self.label_description = Some(desc.into()); self
    }
    pub fn help_text(mut self, help: impl Into<SharedString>) -> Self {
        self.help_text = Some(help.into()); self
    }
    pub fn invalid_feedback(mut self, msg: impl Into<SharedString>) -> Self {
        self.feedback = Some(msg.into()); self.validation = ValidationState::Invalid; self
    }
    pub fn valid_feedback(mut self, msg: impl Into<SharedString>) -> Self {
        self.feedback = Some(msg.into()); self.validation = ValidationState::Valid; self
    }
    pub fn layout(mut self, layout: GlFormGroupLayout) -> Self { self.layout = layout; self }
    pub fn control(mut self, el: impl IntoElement) -> Self {
        self.control = Some(el.into_any_element()); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        let subtle = t.text_subtle.hsla();

        let mut label_row = div().flex().items_center().gap(px(SpacingScale::S2)).child(
            div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight())
                .text_color(t.text_heading.hsla()).child(self.label),
        );
        if self.optional {
            label_row = label_row.child(
                div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Normal.weight())
                    .text_color(t.text_strong.hsla()).child("(optional)"),
            );
        }

        let mut head = div().flex().flex_col().gap(px(SpacingScale::S2)).child(label_row);
        if let Some(desc) = self.label_description {
            head = head.child(text_row(desc, subtle));
        }

        let mut body = div().flex_1().min_w_0().flex().flex_col().gap(px(SpacingScale::S3));
        if let Some(ctrl) = self.control {
            body = body.child(ctrl);
        }
        if let Some(fb) = self.feedback {
            let color = match self.validation {
                ValidationState::Invalid => c.danger_text,
                ValidationState::Valid => c.success_text,
                ValidationState::Neutral => subtle,
            };
            body = body.child(text_row(fb, color));
        }
        if let Some(help) = self.help_text {
            body = body.child(text_row(help, subtle));
        }

        let root = div().id(self.id).w_full().flex();
        match self.layout {
            GlFormGroupLayout::Vertical => root.flex_col().gap(px(SpacingScale::S3)).child(head),
            GlFormGroupLayout::Horizontal => root
                .items_start()
                .gap(px(SpacingScale::S4))
                .child(div().w(px(180.0)).flex_shrink_0().child(head)),
        }
        .child(body)
        .into_any_element()
    }
}

/// Static text addon inside [`GlFormInputGroup`] (`control.background.color.concatenation`, `14px`).
pub struct GlInputGroupText { text: SharedString }

impl GlInputGroupText {
    pub fn new(text: impl Into<SharedString>) -> Self { Self { text: text.into() } }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        div()
            .h_full().flex().items_center().px(px(SpacingScale::S4))
            .bg(c.bg_concatenation).text_size(TypeScale::S300.px())
            .text_color(t.text_default.hsla()).child(self.text)
            .into_any_element()
    }
}

/// Joins prepend addons, main control, and append addons with one shared `8px` outer border.
pub struct GlFormInputGroup {
    id: ElementId,
    prepends: Vec<AnyElement>,
    control: Option<AnyElement>,
    appends: Vec<AnyElement>,
    validation: ValidationState,
}

impl GlFormInputGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(), prepends: Vec::new(), control: None,
            appends: Vec::new(), validation: ValidationState::Neutral,
        }
    }
    pub fn prepend(mut self, el: impl IntoElement) -> Self {
        self.prepends.push(el.into_any_element()); self
    }
    pub fn control(mut self, el: impl IntoElement) -> Self {
        self.control = Some(el.into_any_element()); self
    }
    pub fn append(mut self, el: impl IntoElement) -> Self {
        self.appends.push(el.into_any_element()); self
    }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }

    pub fn render(self, cx: &App) -> AnyElement {
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        let border = c.border_for(self.validation);
        let mut row = div()
            .id(self.id).w_full().h(px(32.0)).flex().items_stretch()
            .rounded(BorderRadius::Lg.px()).border_1().border_color(border).bg(c.bg);

        for (ix, pre) in self.prepends.into_iter().enumerate() {
            let mut slot = div().flex().items_center().border_r_1().border_color(border).child(pre);
            if ix == 0 { slot = slot.rounded_l(BorderRadius::Lg.px()).overflow_hidden(); }
            row = row.child(slot);
        }
        if let Some(ctrl) = self.control {
            // Keep outer container free of `overflow_hidden` so focused child `FocusRing` shadows stay visible.
            row = row.child(div().flex_1().min_w_0().mx(px(-1.0)).my(px(-1.0)).child(ctrl));
        }
        let app_len = self.appends.len();
        for (ix, app) in self.appends.into_iter().enumerate() {
            let mut slot = div().flex().items_center().border_l_1().border_color(border).child(app);
            if ix + 1 == app_len { slot = slot.rounded_r(BorderRadius::Lg.px()).overflow_hidden(); }
            row = row.child(slot);
        }
        row.into_any_element()
    }
}
