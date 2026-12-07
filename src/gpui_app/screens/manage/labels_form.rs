use gpui_kit::{
    component::input::{InputEvent, InputState, TextareaState},
    div, px, rgb, AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, TestSupportExt as _, Window,
};

use crate::gitlab::{ProjectLabel, LABEL_COLOR_PRESETS};

use super::super::super::pajamas::{
    components::{
        parse_label_hex, GlAlert, GlAlertVariant, GlButton, GlButtonCategory, GlButtonSize,
        GlButtonVariant, GlLabel,
    },
    forms::{FormInputWidth, GlFormInput, GlFormTextarea, ValidationState},
    foundations::{BorderRadius, FontWeightToken, SpacingScale, TypeScale},
    tokens::ActivePajamasTokens as _,
};
use super::super::super::state::LabelFormBreadcrumb;
use super::labels::LabelsView;
use super::labels_model::{is_valid_label_hex, preview_label_hex, DEFAULT_LABEL_HEX};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelFormSnapshot {
    pub title: String,
    pub description: String,
    pub color: String,
}

pub struct LabelFormState {
    pub editing_id: Option<u64>,
    pub title_input: Entity<InputState>,
    pub desc_input: Entity<TextareaState>,
    pub color_input: Entity<InputState>,
    pub initial: LabelFormSnapshot,
    pub submitting: bool,
    pub error: Option<String>,
    pub _subs: Vec<Subscription>,
}

impl LabelFormState {
    pub fn is_dirty(&self, cx: &App) -> bool {
        self.title_input.read(cx).value().as_ref() != self.initial.title.as_str()
            || self.desc_input.read(cx).value().as_ref() != self.initial.description.as_str()
            || self.color_input.read(cx).value().as_ref() != self.initial.color.as_str()
    }
}

impl LabelsView {
    pub(super) fn sync_label_form_breadcrumb(&self, mode: Option<LabelFormBreadcrumb>, cx: &mut Context<Self>) {
        let tab_id = self.tab_id;
        self.state.update(cx, |s, cx| {
            if let Some(tab) = s.tab_mut(tab_id)
                && tab.summary.label_form_mode != mode
            {
                tab.summary.label_form_mode = mode;
                cx.notify();
            }
        });
    }

    pub fn open_new_label_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let can_manage = self.state.read(cx).tab(self.tab_id).is_some_and(|t| t.project_permissions.can_manage_labels());
        if !can_manage { return; }
        self.open_label_form_inner(None, String::new(), String::new(), DEFAULT_LABEL_HEX.to_string(), window, cx);
        self.sync_label_form_breadcrumb(Some(LabelFormBreadcrumb::New), cx);
    }

    pub fn open_edit_label_form(&mut self, label: &ProjectLabel, window: &mut Window, cx: &mut Context<Self>) {
        let can_manage = self.state.read(cx).tab(self.tab_id).is_some_and(|t| t.project_permissions.can_manage_labels());
        if !can_manage || !label.is_project_label { return; }
        let color = if is_valid_label_hex(&label.color) { label.color.clone() } else { DEFAULT_LABEL_HEX.to_string() };
        self.open_label_form_inner(
            Some(label.id), label.name.clone(), label.description.clone().unwrap_or_default(), color, window, cx,
        );
        self.sync_label_form_breadcrumb(Some(LabelFormBreadcrumb::Edit(label.name.clone())), cx);
    }

    fn open_label_form_inner(
        &mut self, editing_id: Option<u64>, title: String, description: String, color: String,
        window: &mut Window, cx: &mut Context<Self>,
    ) {
        let initial = LabelFormSnapshot { title: title.clone(), description: description.clone(), color: color.clone() };
        let title_input = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. bug or type::feature"));
        let desc_input = cx.new(|cx| TextareaState::new(window, cx).placeholder("Describe when to use this label…"));
        let color_input = cx.new(|cx| InputState::new(window, cx).placeholder("#6699cc"));
        title_input.update(cx, |i, cx| i.set_value(title, window, cx));
        desc_input.update(cx, |i, cx| i.set_value(description, window, cx));
        color_input.update(cx, |i, cx| i.set_value(color, window, cx));
        let sub_t = cx.subscribe_in(&title_input, window, |_, _, ev: &InputEvent, _, cx| if matches!(ev, InputEvent::Change) { cx.notify(); });
        let sub_c = cx.subscribe_in(&color_input, window, |_, _, ev: &InputEvent, _, cx| if matches!(ev, InputEvent::Change) { cx.notify(); });
        self.form = Some(LabelFormState {
            editing_id, title_input, desc_input, color_input, initial, submitting: false, error: None,
            _subs: vec![sub_t, sub_c],
        });
        self.open_row_menu = None;
        cx.notify();
    }

    pub fn close_label_form(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        self.sync_label_form_breadcrumb(None, cx);
        cx.notify();
    }
}

fn hex_to_rgb_u32(raw: &str) -> u32 {
    let (r, g, b) = parse_label_hex(raw);
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

pub fn render_label_form(form: &LabelFormState, window: &mut Window, cx: &mut Context<LabelsView>) -> AnyElement {
    let t = cx.pajamas();
    let is_edit = form.editing_id.is_some();
    let title_val = form.title_input.read(cx).value().to_string();
    let raw_color = form.color_input.read(cx).value().to_string();
    let color_valid = is_valid_label_hex(&raw_color);
    let preview_hex = preview_label_hex(&raw_color);
    let swatch_rgb = hex_to_rgb_u32(&preview_hex);
    let preview_title = if title_val.trim().is_empty() { "Label preview".to_string() } else { title_val.trim().to_string() };

    let mut presets_row = div().flex().items_center().flex_wrap().gap(px(SpacingScale::S2));
    for preset in LABEL_COLOR_PRESETS {
        let p_rgb = hex_to_rgb_u32(preset.hex);
        let (col_inp, hex_str) = (form.color_input.clone(), preset.hex.to_string());
        let selected = raw_color.trim().eq_ignore_ascii_case(preset.hex);
        presets_row = presets_row.child(
            div().id(SharedString::from(format!("lbl-preset-{}", preset.hex)))
                .w(px(28.0)).h(px(28.0)).rounded(BorderRadius::Md.px()).bg(rgb(p_rgb)).cursor_pointer()
                .border_2().border_color(if selected { t.text_strong.hsla() } else { t.border_subtle.hsla() })
                .on_click(move |_, w, cx| col_inp.update(cx, |i, cx| i.set_value(hex_str.clone(), w, cx))),
        );
    }

    let (ent_sub, ent_cancel) = (cx.entity().clone(), cx.entity().clone());
    let mut card = div().id("label-form").w_full().max_w(px(720.0)).flex().flex_col().gap(px(SpacingScale::S4))
        .child(div().text_size(TypeScale::S600.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla())
            .child(if is_edit { "Edit label" } else { "New label" }))
        .child(div().flex().items_center().gap(px(SpacingScale::S2))
            .child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child("Preview:"))
            .child(GlLabel::new("lbl-form-preview", preview_title, preview_hex).render(cx)));

    if let Some(err) = &form.error {
        card = card.child(GlAlert::new("lbl-form-err", err.clone()).variant(GlAlertVariant::Danger).dismissible(false).render(window, cx));
    }
    card = card
        .child(div().flex().flex_col().gap(px(6.0))
            .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_strong.hsla()).child("Title"))
            .child(GlFormInput::new("lbl-title-inp", form.title_input.clone()).disabled(form.submitting).render(cx)))
        .child(div().flex().flex_col().gap(px(6.0))
            .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_strong.hsla()).child("Description (optional)"))
            .child(GlFormTextarea::new("lbl-desc-inp", form.desc_input.clone()).height(88.0).disabled(form.submitting).render(cx)))
        .child(div().flex().flex_col().gap(px(8.0))
            .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_strong.hsla()).child("Background color"))
            .child(div().flex().items_center().gap(px(SpacingScale::S3))
                .child(div().w(px(32.0)).h(px(32.0)).rounded(BorderRadius::Md.px()).border_1().border_color(t.border_default.hsla()).bg(rgb(swatch_rgb)))
                .child(GlFormInput::new("lbl-color-inp", form.color_input.clone()).width(FormInputWidth::Sm).monospace(true)
                    .validation(if color_valid { ValidationState::Neutral } else { ValidationState::Invalid })
                    .disabled(form.submitting).render(cx)))
            .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child("Choose any color or select a GitLab preset below:"))
            .child(presets_row))
        .child(div().pt(px(SpacingScale::S2)).flex().items_center().gap(px(SpacingScale::S3))
            .child(GlButton::new("lbl-submit").label(if is_edit { "Save changes" } else { "Create label" })
                .variant(GlButtonVariant::Confirm).loading(form.submitting).disabled(form.submitting || title_val.trim().is_empty() || !color_valid)
                .on_click(move |_, w, cx| ent_sub.update(cx, |v, cx| v.submit_label_form(w, cx))).render(cx))
            .child(GlButton::new("lbl-cancel").label("Cancel").category(GlButtonCategory::Secondary).size(GlButtonSize::Medium)
                .disabled(form.submitting).on_click(move |_, _, cx| ent_cancel.update(cx, |v, cx| v.close_label_form(cx))).render(cx)));

    card.test_support().into_any_element()
}
