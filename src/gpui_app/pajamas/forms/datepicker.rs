//! Pajamas `GlDatepicker`, `GlDaterangePicker`, and `GlFormDate` wrapping
//! `gpui_kit::component::{calendar, date_picker}` with range constraints.

use std::rc::Rc;

use gpui_kit::{
    component::{
        calendar::{Calendar, CalendarState},
        date_picker::{DatePicker, DatePickerState},
        input::{Input, InputState},
        Disableable as _, Sizable as _,
    },
    div, px, AnyElement, App, AppContext as _, ElementId, Entity, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::GlClearIconButton;
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _};

use super::{FormControlColors, FormInputWidth, ValidationState};

/// Civil `(year, month, day)` date tuple with zero external date crate churn.
pub type IsoDate = (i32, u8, u8);

/// Parse strict `YYYY-MM-DD` date string.
pub fn parse_iso_date(raw: &str) -> Option<IsoDate> {
    let p: Vec<&str> = raw.trim().split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 { return None; }
    let (y, m, d): (i32, u8, u8) = (p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
    let max_d = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 },
        _ => return None,
    };
    if d == 0 || d > max_d { return None; }
    Some((y, m, d))
}

fn days_from_civil((y, m, d): IsoDate) -> i64 {
    let y = i64::from(y) - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = i64::from(m) + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DateConstraint {
    pub min_date: Option<IsoDate>,
    pub max_date: Option<IsoDate>,
    pub max_range_days: Option<u32>,
}

/// Validate a `[start, end]` range against [`DateConstraint`].
pub fn validate_date_range(start: IsoDate, end: IsoDate, c: &DateConstraint) -> Result<u32, &'static str> {
    if end < start { return Err("End date must be on or after start date"); }
    if let Some(min) = c.min_date && start < min { return Err("Start date is before minimum allowed date"); }
    if let Some(max) = c.max_date && end > max { return Err("End date exceeds maximum allowed date"); }
    let span = (days_from_civil(end) - days_from_civil(start)) as u32;
    if let Some(limit) = c.max_range_days && span > limit {
        return Err("Selected date range exceeds maximum allowed span");
    }
    Ok(span)
}

/// Pajamas single-date picker wrapping `gpui_kit::component::date_picker::DatePicker`.
pub struct GlDatepicker {
    id: ElementId,
    state: Entity<DatePickerState>,
    placeholder: SharedString,
    width: FormInputWidth,
    validation: ValidationState,
    cleanable: bool,
    disabled: bool,
}

impl GlDatepicker {
    pub fn new_state(window: &mut Window, cx: &mut App) -> Entity<DatePickerState> {
        cx.new(|cx| DatePickerState::new(window, cx).date_format("%Y-%m-%d"))
    }
    pub fn new(id: impl Into<ElementId>, state: Entity<DatePickerState>) -> Self {
        Self { id: id.into(), state, placeholder: "YYYY-MM-DD".into(), width: FormInputWidth::Md, validation: ValidationState::Neutral, cleanable: true, disabled: false }
    }
    pub fn placeholder(mut self, p: impl Into<SharedString>) -> Self { self.placeholder = p.into(); self }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn cleanable(mut self, c: bool) -> Self { self.cleanable = c; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let c = FormControlColors::resolve(dark);
        let bg = token_color("datepicker.background.color", dark).unwrap_or(c.bg);
        let mut wrap = div().id(self.id).rounded(BorderRadius::Md.px()).border_1()
            .border_color(c.border_for(self.validation)).bg(bg);
        if self.disabled { wrap = wrap.opacity(0.5); }
        wrap = match self.width.fixed_px() { Some(w) => wrap.w(w), None => wrap.w_full() };
        wrap.child(DatePicker::new(&self.state).placeholder(self.placeholder).cleanable(self.cleanable && !self.disabled).disabled(self.disabled).appearance(false).small())
            .into_any_element()
    }
}

/// Pajamas two-month date range picker wrapping `DatePickerState::range`.
pub struct GlDaterangePicker {
    id: ElementId,
    state: Entity<DatePickerState>,
    placeholder: SharedString,
    width: FormInputWidth,
    validation: ValidationState,
    constraint: DateConstraint,
}

impl GlDaterangePicker {
    pub fn new_state(window: &mut Window, cx: &mut App) -> Entity<DatePickerState> {
        cx.new(|cx| DatePickerState::range(window, cx).date_format("%Y-%m-%d").number_of_months(2))
    }
    pub fn new(id: impl Into<ElementId>, state: Entity<DatePickerState>) -> Self {
        Self { id: id.into(), state, placeholder: "YYYY-MM-DD — YYYY-MM-DD".into(), width: FormInputWidth::Lg, validation: ValidationState::Neutral, constraint: DateConstraint::default() }
    }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn constraint(mut self, c: DateConstraint) -> Self { self.constraint = c; self }
    pub fn get_constraint(&self) -> DateConstraint { self.constraint }

    pub fn render(self, cx: &App) -> AnyElement {
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        let mut wrap = div().id(self.id).rounded(BorderRadius::Md.px()).border_1()
            .border_color(c.border_for(self.validation)).bg(c.bg);
        wrap = match self.width.fixed_px() { Some(w) => wrap.w(w), None => wrap.w_full() };
        wrap.child(DatePicker::new(&self.state).placeholder(self.placeholder).number_of_months(2).cleanable(true).appearance(false).small())
            .into_any_element()
    }
}

type ClearCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Inline `YYYY-MM-DD` date field with calendar icon, clear button, and optional inline `Calendar`.
pub struct GlFormDate {
    id: ElementId,
    input: Entity<InputState>,
    calendar: Option<Entity<CalendarState>>,
    validation: ValidationState,
    on_clear: Option<ClearCb>,
}

impl GlFormDate {
    pub fn new(id: impl Into<ElementId>, input: Entity<InputState>) -> Self {
        Self { id: id.into(), input, calendar: None, validation: ValidationState::Neutral, on_clear: None }
    }
    pub fn calendar(mut self, cal: Entity<CalendarState>) -> Self { self.calendar = Some(cal); self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn on_clear(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f)); self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let c = FormControlColors::resolve(cx.pajamas_is_dark());
        let has_val = !self.input.read(cx).value().is_empty();
        let mut row = div()
            .flex().items_center().gap(px(SpacingScale::S2)).px(px(SpacingScale::S2)).py(px(1.0))
            .rounded(BorderRadius::Md.px()).border_1().border_color(c.border_for(self.validation)).bg(c.bg)
            .child(GlIcon::new("calendar").size(GlIconSize::Px16).color(cx.pajamas().icon_subtle.hsla()).build(cx))
            .child(div().flex_1().min_w_0().child(Input::new(&self.input).appearance(false).bordered(false).small()));
        if has_val {
            let (inp, cb) = (self.input.clone(), self.on_clear);
            row = row.child(
                GlClearIconButton::new(ElementId::NamedChild(self.id.clone().into(), "clr".into()))
                    .on_click(move |_, w, cx| {
                        inp.update(cx, |s, cx| s.set_value("", w, cx));
                        if let Some(cb) = &cb { cb(w, cx); }
                    }).render(cx),
            );
        }
        let mut col = div().id(self.id).flex().flex_col().gap(px(SpacingScale::S2)).child(row);
        if let Some(cal) = &self.calendar { col = col.child(div().text_size(TypeScale::S200.px()).child(Calendar::new(cal))); }
        col.into_any_element()
    }
}
