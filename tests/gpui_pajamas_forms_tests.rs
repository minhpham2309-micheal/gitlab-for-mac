//! Headless GPUI integration tests for Phase 7 Form Elements (16/16) & Multi-Step Form Template.

use gpui_kit::{
    component::{
        calendar::CalendarState,
        date_picker::DatePickerState,
        input::{InputState, TextareaState},
        select::{SearchableVec, SelectState},
    },
    div, point, px, size, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _,
    Render, Styled as _, TestAppContext, Window, WindowBounds, WindowOptions,
};

use gitlab_for_mac::gpui_app::init_app;
use gitlab_for_mac::gpui_app::pajamas::forms::{
    FormInputWidth, GlDatepicker, GlDaterangePicker, GlFormCharacterCount, GlFormCheckbox,
    GlFormCheckboxGroup, GlFormCheckboxOption, GlFormCombobox, GlFormDate, GlFormGroup,
    GlFormInput, GlFormInputGroup, GlFormPasswordInput, GlFormRadioGroup, GlFormRadioOption,
    GlFormSelect, GlFormTextarea, GlInputGroupText, GlMultiStepFormTemplate, GlMultiStepItem,
    GlSelectOption, ValidationState,
};

struct Phase7FormsView {
    text_in: Entity<InputState>,
    pass_in: Entity<InputState>,
    area_in: Entity<TextareaState>,
    combo_in: Entity<InputState>,
    date_in: Entity<InputState>,
    select_st: Entity<SelectState<SearchableVec<GlSelectOption>>>,
    dp_st: Entity<DatePickerState>,
    drp_st: Entity<DatePickerState>,
    cal_st: Entity<CalendarState>,
    indeterminate: bool,
    step: usize,
    can_advance: bool,
}

impl Render for Phase7FormsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pass_widget = GlFormPasswordInput::new("pw7", self.pass_in.clone());
        let pass_dbg = format!("{pass_widget:?}");
        assert!(pass_dbg.contains("[REDACTED]"));

        let steps = vec![
            GlMultiStepItem::new("s1", "Connection").can_advance(self.can_advance),
            GlMultiStepItem::new("s2", "Review"),
        ];

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                GlFormGroup::new("fg7", "Project slug")
                    .optional(true)
                    .help_text("Lowercase letters and dashes.")
                    .control(
                        GlFormInputGroup::new("ig7")
                            .prepend(GlInputGroupText::new("https://gitlab.example.com/").render(cx))
                            .control(GlFormInput::new("in7", self.text_in.clone()).width(FormInputWidth::Full).render(cx))
                            .render(cx),
                    )
                    .render(cx),
            )
            .child(pass_widget.render(window, cx))
            .child(GlFormTextarea::new("ta7", self.area_in.clone()).height(64.0).render(cx))
            .child(GlFormCharacterCount::new("hello", 20).render(cx))
            .child(
                GlFormCheckbox::new("cb7", "Select all items")
                    .indeterminate(self.indeterminate)
                    .help("Partially selected")
                    .render(cx),
            )
            .child(
                GlFormCheckboxGroup::new(
                    "cbg7",
                    vec![GlFormCheckboxOption::new("a", "Alpha"), GlFormCheckboxOption::new("b", "Beta")],
                    vec!["a".into()],
                )
                .inline(true)
                .render(cx),
            )
            .child(
                GlFormRadioGroup::new(
                    "rg7",
                    vec![GlFormRadioOption::new("Public"), GlFormRadioOption::new("Private")],
                    Some(1),
                )
                .horizontal()
                .render(cx),
            )
            .child(GlFormSelect::new("sel7", self.select_st.clone()).width(FormInputWidth::Md).render(cx))
            .child(
                GlFormCombobox::new("cmb7", self.combo_in.clone(), vec!["main".into(), "develop".into()])
                    .render(window, cx),
            )
            .child(GlDatepicker::new("dp7", self.dp_st.clone()).render(cx))
            .child(GlDaterangePicker::new("drp7", self.drp_st.clone()).render(cx))
            .child(
                GlFormDate::new("fd7", self.date_in.clone())
                    .calendar(self.cal_st.clone())
                    .validation(ValidationState::Valid)
                    .render(cx),
            )
            .child(
                GlMultiStepFormTemplate::new("ms7", steps, self.step)
                    .body(div().child("Step body"))
                    .render(window, cx),
            )
    }
}

#[gpui_kit::test]
fn phase7_forms_password_redaction_clear_indeterminate_and_multistep(cx: &mut TestAppContext) {
    cx.update(init_app);
    let (window, view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            |window, cx| {
                let text_in = cx.new(|cx| InputState::new(window, cx).placeholder("slug"));
                let pass_in = GlFormPasswordInput::new_masked_state("PAT token", window, cx);
                let area_in = cx.new(|cx| TextareaState::new(window, cx).placeholder("Notes"));
                let combo_in = cx.new(|cx| InputState::new(window, cx).placeholder("Branch"));
                let date_in = cx.new(|cx| InputState::new(window, cx).placeholder("YYYY-MM-DD"));
                let select_st = GlFormSelect::new_state(
                    vec![GlSelectOption::new("1", "Maintainer"), GlSelectOption::new("2", "Developer")],
                    Some(0),
                    window,
                    cx,
                );
                let dp_st = GlDatepicker::new_state(window, cx);
                let drp_st = GlDaterangePicker::new_state(window, cx);
                let cal_st = cx.new(|cx| CalendarState::new(window, cx));
                cx.new(|_| Phase7FormsView {
                    text_in,
                    pass_in,
                    area_in,
                    combo_in,
                    date_in,
                    select_st,
                    dp_st,
                    drp_st,
                    cal_st,
                    indeterminate: true,
                    step: 0,
                    can_advance: false,
                })
            },
        )
        .expect("open phase7 window")
    });

    cx.update_window(window, |_, win, cx| {
        let pass = view.read(cx).pass_in.clone();
        pass.update(cx, |s, cx| s.set_value("aaaaaaaaaaaa", win, cx));
        win.draw(cx).clear(cx);

        // Explicit secret clear wipes token cleanly.
        GlFormPasswordInput::clear(&pass, win, cx);
        assert_eq!(pass.read(cx).value().as_ref(), "");

        // Advance multi-step and toggle indeterminate checkbox.
        view.update(cx, |v, cx| {
            v.indeterminate = false;
            v.can_advance = true;
            v.step = 1;
            cx.notify();
        });
        win.draw(cx).clear(cx);
    })
    .expect("verify phase7 form interactions");
}
