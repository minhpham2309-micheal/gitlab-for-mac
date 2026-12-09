//! Pajamas `GlDatepicker`, `GlFormDate`, and ISO date validation utilities.

use std::rc::Rc;

use gpui_kit::{
    component::{
        calendar::{Calendar, CalendarState},
        date_picker::{DatePicker, DatePickerState},
        input::{Input, InputState},
        Disableable as _, FocusableExt as _, Sizable as _,
    },
    div, px, AnyElement, App, AppContext as _, ElementId, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window,
};

use crate::gpui_app::pajamas::components::GlClearIconButton;
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _};

use super::{apply_control_frame, ControlFrameOpts, FormControlColors, FormInputWidth, ValidationState};

pub use super::daterange_picker::GlDaterangePicker;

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

/// Pajamas single-date picker using `control.background.color.*` and `8px`/`32px` control shell.
#[derive(IntoElement)]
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
    pub fn render(self, _cx: &App) -> AnyElement { self.into_any_element() }
}

impl RenderOnce for GlDatepicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.pajamas_is_dark();
        let c = FormControlColors::resolve(dark);
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let wrap = self.width.apply_max_width(apply_control_frame(
            div().id(self.id).h(px(32.0)).flex().items_center().text_size(TypeScale::S300.px()),
            c,
            ControlFrameOpts { dark, validation: self.validation, disabled: self.disabled, focused, ..Default::default() },
        ));
        wrap.child(div().flex_1().min_w_0().child(
            DatePicker::new(&self.state).placeholder(self.placeholder)
                .cleanable(self.cleanable && !self.disabled).disabled(self.disabled)
                .appearance(false).focus_ring(false).small(),
        ))
    }
}

type ClearCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Inline `YYYY-MM-DD` date field with right-side calendar icon, clear button, and optional `Calendar`.
#[derive(IntoElement)]
pub struct GlFormDate {
    id: ElementId,
    input: Entity<InputState>,
    calendar: Option<Entity<CalendarState>>,
    validation: ValidationState,
    disabled: bool,
    on_clear: Option<ClearCb>,
}

impl GlFormDate {
    pub fn new(id: impl Into<ElementId>, input: Entity<InputState>) -> Self {
        Self { id: id.into(), input, calendar: None, validation: ValidationState::Neutral, disabled: false, on_clear: None }
    }
    pub fn calendar(mut self, cal: Entity<CalendarState>) -> Self { self.calendar = Some(cal); self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn on_clear(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f)); self
    }
    pub fn render(self, _cx: &App) -> AnyElement { self.into_any_element() }
}

impl RenderOnce for GlFormDate {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.pajamas_is_dark();
        let c = FormControlColors::resolve(dark);
        let focused = self.input.read(cx).focus_handle(cx).is_focused(window);
        let has_val = !self.input.read(cx).value().is_empty();
        let mut row = apply_control_frame(
            div().h(px(32.0)).flex().items_center().gap(px(SpacingScale::S2))
                .px(px(SpacingScale::S4)).text_size(TypeScale::S300.px()),
            c,
            ControlFrameOpts { dark, validation: self.validation, disabled: self.disabled, focused, ..Default::default() },
        )
        .child(div().flex_1().min_w_0().child(
            Input::new(&self.input).appearance(false).bordered(false).focus_ring(false).px_0().small().disabled(self.disabled),
        ));
        if has_val && !self.disabled {
            let (inp, cb) = (self.input.clone(), self.on_clear);
            row = row.child(
                GlClearIconButton::new(ElementId::NamedChild(self.id.clone().into(), "clr".into()))
                    .on_click(move |_, w, cx| {
                        inp.update(cx, |s, cx| s.set_value("", w, cx));
                        if let Some(cb) = &cb { cb(w, cx); }
                    })
                    .render(cx),
            );
        }
        row = row.child(GlIcon::new("calendar").size(GlIconSize::Px16).color(cx.pajamas().icon_subtle.hsla()).build(cx));
        let mut col = div().id(self.id).flex().flex_col().gap(px(SpacingScale::S2)).child(row);
        if let Some(cal) = &self.calendar {
            let cal_bg = require_token_color(k::DATEPICKER_BACKGROUND_COLOR, dark);
            col = col.child(
                div().p(px(SpacingScale::S3)).rounded(BorderRadius::Lg.px()).bg(cal_bg)
                    .shadow(ShadowLevel::Md.box_shadows(dark)).text_size(TypeScale::S300.px())
                    .child(Calendar::new(cal)),
            );
        }
        col
    }
}
