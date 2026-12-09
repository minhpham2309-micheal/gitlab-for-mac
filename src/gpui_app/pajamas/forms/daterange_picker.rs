//! Pajamas `GlDaterangePicker`: dual interactive `From`/`To` fields with active [`DateConstraint`] validation.

use gpui_kit::{
    component::{
        calendar::Date,
        date_picker::{DatePicker, DatePickerState},
        Disableable as _, FocusableExt as _, Sizable as _,
    },
    div, px, AnyElement, App, AppContext as _, ElementId, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::datepicker::{validate_date_range, DateConstraint, IsoDate};
use super::{apply_control_frame, ControlFrameOpts, FormControlColors, FormInputWidth, ValidationState};

/// Pajamas dual `From`/`To` date range picker with active [`DateConstraint`] validation.
#[derive(IntoElement)]
pub struct GlDaterangePicker {
    id: ElementId,
    state: Entity<DatePickerState>,
    end_state: Option<Entity<DatePickerState>>,
    placeholder: SharedString,
    from_label: SharedString,
    to_label: SharedString,
    width: FormInputWidth,
    validation: ValidationState,
    constraint: DateConstraint,
    disabled: bool,
}

impl GlDaterangePicker {
    pub fn new_state(window: &mut Window, cx: &mut App) -> Entity<DatePickerState> {
        cx.new(|cx| DatePickerState::range(window, cx).date_format("%Y-%m-%d").number_of_months(2))
    }
    pub fn new(id: impl Into<ElementId>, state: Entity<DatePickerState>) -> Self {
        Self {
            id: id.into(), state, end_state: None, placeholder: "YYYY-MM-DD".into(),
            from_label: "From".into(), to_label: "To".into(),
            width: FormInputWidth::Lg, validation: ValidationState::Neutral,
            constraint: DateConstraint::default(), disabled: false,
        }
    }
    pub fn end_state(mut self, state: Entity<DatePickerState>) -> Self { self.end_state = Some(state); self }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn constraint(mut self, c: DateConstraint) -> Self { self.constraint = c; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn get_constraint(&self) -> DateConstraint { self.constraint }

    /// Validate the live selected range against [`DateConstraint`].
    pub fn validate(&self, cx: &App) -> Result<Option<u32>, &'static str> {
        let to_iso = |d: Date| -> Option<IsoDate> {
            match d {
                Date::Single(Some(c)) | Date::Range(Some(c), _) => Some((i32::from(c.year()), c.month() as u8, c.day() as u8)),
                _ => None,
            }
        };
        if let Some(end_st) = &self.end_state {
            if let (Some(start), Some(end)) = (to_iso(self.state.read(cx).date()), to_iso(end_st.read(cx).date())) {
                return validate_date_range(start, end, &self.constraint).map(Some);
            }
            return Ok(None);
        }
        match self.state.read(cx).date() {
            Date::Range(Some(s), Some(e)) => {
                let start = (i32::from(s.year()), s.month() as u8, s.day() as u8);
                let end = (i32::from(e.year()), e.month() as u8, e.day() as u8);
                validate_date_range(start, end, &self.constraint).map(Some)
            }
            _ => Ok(None),
        }
    }

    pub fn render(self, _cx: &App) -> AnyElement { self.into_any_element() }
}

impl RenderOnce for GlDaterangePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (dark, t) = (cx.pajamas_is_dark(), cx.pajamas());
        let c = FormControlColors::resolve(dark);
        let range_err = self.validate(cx).err();
        let validation = if range_err.is_some() { ValidationState::Invalid } else { self.validation };
        let focused = !self.disabled && self.state.read(cx).focus_handle(cx).is_focused(window);

        let from_box = apply_control_frame(
            div().h(px(32.0)).flex().items_center().text_size(TypeScale::S300.px()),
            c, ControlFrameOpts { dark, validation, disabled: self.disabled, focused, ..Default::default() },
        )
        .child(div().flex_1().min_w_0().child(
            DatePicker::new(&self.state).placeholder(self.placeholder.clone())
                .number_of_months(if self.end_state.is_some() { 1 } else { 2 })
                .cleanable(!self.disabled).disabled(self.disabled).appearance(false).focus_ring(false).small(),
        ))
        .into_any_element();

        let to_box = if let Some(end_st) = &self.end_state {
            let end_focused = !self.disabled && end_st.read(cx).focus_handle(cx).is_focused(window);
            apply_control_frame(
                div().h(px(32.0)).flex().items_center().text_size(TypeScale::S300.px()),
                c, ControlFrameOpts { dark, validation, disabled: self.disabled, focused: end_focused, ..Default::default() },
            )
            .child(div().flex_1().min_w_0().child(
                DatePicker::new(end_st).placeholder(self.placeholder)
                    .cleanable(!self.disabled).disabled(self.disabled).appearance(false).focus_ring(false).small(),
            ))
            .into_any_element()
        } else {
            let (to_text, to_has_val): (SharedString, bool) = match self.state.read(cx).date() {
                Date::Range(_, Some(end)) => (end.to_string().into(), true),
                _ => (self.placeholder, false),
            };
            let st_to = self.state.clone();
            let mut box_el = apply_control_frame(
                div().id(ElementId::NamedChild(self.id.clone().into(), "to".into()))
                    .h(px(32.0)).flex().items_center().justify_between().px(px(SpacingScale::S4))
                    .text_size(TypeScale::S300.px())
                    .text_color(if to_has_val { t.text_default.hsla() } else { c.placeholder }),
                c, ControlFrameOpts { dark, validation, disabled: self.disabled, ..Default::default() },
            )
            .child(to_text)
            .child(GlIcon::new("calendar").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx));
            if !self.disabled {
                box_el = box_el.cursor_pointer().on_click(move |_, w, cx| {
                    let fh = st_to.read(cx).focus_handle(cx);
                    w.focus(&fh, cx);
                });
            }
            box_el.into_any_element()
        };

        let field = |label: SharedString, ctrl: AnyElement| {
            div().flex_1().min_w_0().flex().flex_col().gap(px(SpacingScale::S2))
                .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight())
                    .text_color(t.text_heading.hsla()).child(label))
                .child(ctrl)
        };
        let fields = div().flex().items_end().gap(px(SpacingScale::S3))
            .child(field(self.from_label, from_box))
            .child(field(self.to_label, to_box));

        let mut root = self.width.apply_max_width(
            div().id(self.id).flex().flex_col().gap(px(SpacingScale::S2)),
        ).child(fields);
        if let Some(err) = range_err {
            root = root.child(div().text_size(TypeScale::S300.px()).text_color(c.danger_text).child(err));
        }
        root
    }
}
