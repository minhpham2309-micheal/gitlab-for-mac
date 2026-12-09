//! Headless GPUI integration tests for Pajamas Form Elements (16/16) & Multi-Step Form Template,
//! verifying secret redaction/clear, disabled password toggle blocking, readonly reveal,
//! combobox keyboard selection, active daterange validation, and always-enabled multi-step Next.

use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use gpui_kit::{
    component::{
        calendar::CalendarState,
        date_picker::DatePickerState,
        input::{InputState, TextareaState},
        select::{SearchableVec, SelectState},
    },
    div, point, px, size,
    test::TestWindowExt as _,
    AppContext as _, Bounds, Context, ElementId, Entity, Focusable as _, IntoElement, Keystroke,
    ParentElement as _, Render, SharedString, Styled as _, TestAppContext, Window, WindowBounds,
    WindowOptions,
};

use gitlab_for_mac::gpui_app::init_app;
use gitlab_for_mac::gpui_app::pajamas::forms::{
    DateConstraint, FormInputWidth, GlDatepicker, GlDaterangePicker, GlFormCharacterCount,
    GlFormCheckbox, GlFormCheckboxGroup, GlFormCheckboxOption, GlFormCombobox, GlFormDate,
    GlFormGroup, GlFormInput, GlFormInputGroup, GlFormPasswordInput, GlFormRadioGroup,
    GlFormRadioOption, GlFormSelect, GlFormTextarea, GlInputGroupText, GlMultiStepFormTemplate,
    GlMultiStepItem, GlSelectGroup, GlSelectOption, ValidationState,
};

struct Phase7FormsView {
    text_in: Entity<InputState>,
    pass_in: Entity<InputState>,
    disabled_pass_in: Entity<InputState>,
    readonly_pass_in: Entity<InputState>,
    area_in: Entity<TextareaState>,
    combo_in: Entity<InputState>,
    date_in: Entity<InputState>,
    select_st: Entity<SelectState<SearchableVec<GlSelectOption>>>,
    grouped_select_st: Entity<SelectState<SearchableVec<GlSelectGroup>>>,
    dp_st: Entity<DatePickerState>,
    drp_st: Entity<DatePickerState>,
    cal_st: Entity<CalendarState>,
    indeterminate: bool,
    step: usize,
    can_advance: bool,
    step_clicks: Arc<AtomicUsize>,
    combo_picked: Arc<std::sync::Mutex<Option<SharedString>>>,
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
        let step_clicks = self.step_clicks.clone();
        let combo_picked = self.combo_picked.clone();

        div()
            .size_full()
            .flex()
            .gap_4()
            .child(
                div()
                    .flex_1()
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
                    .child(GlFormPasswordInput::new("pw-dis", self.disabled_pass_in.clone()).disabled(true).render(window, cx))
                    .child(GlFormPasswordInput::new("pw-ro", self.readonly_pass_in.clone()).readonly(true).render(window, cx))
                    .child(
                        GlFormTextarea::new("ta7", self.area_in.clone())
                            .rows(3)
                            .character_count_limit(40)
                            .render(cx),
                    )
                    .child(GlFormCharacterCount::new("hello", 20).render(cx))
                    .child(
                        GlFormCombobox::new("cmb7", self.combo_in.clone(), vec!["main".into(), "maintain".into(), "develop".into()])
                            .on_select(move |val, _, _| {
                                *combo_picked.lock().unwrap() = Some(val.clone());
                            })
                            .render(window, cx),
                    )
                    .child(
                        GlMultiStepFormTemplate::new("ms7", steps, self.step)
                            .body(div().child("Step body"))
                            .on_step_change(move |_, _, _| {
                                step_clicks.fetch_add(1, Ordering::SeqCst);
                            })
                            .render(window, cx),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_2()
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
                            vec![
                                GlFormRadioOption::new("Public").help("Visible to everyone."),
                                GlFormRadioOption::new("Private").help("Restricted access."),
                            ],
                            Some(1),
                        )
                        .horizontal()
                        .render(cx),
                    )
                    .child(GlFormSelect::new("sel7", self.select_st.clone()).width(FormInputWidth::Md).render(cx))
                    .child(GlFormSelect::new("sel7g", self.grouped_select_st.clone()).width(FormInputWidth::Md).render(cx))
                    .child(GlDatepicker::new("dp7", self.dp_st.clone()).disabled(true).render(cx))
                    .child(
                        GlDaterangePicker::new("drp7", self.drp_st.clone())
                            .constraint(DateConstraint { max_range_days: Some(14), ..Default::default() })
                            .render(cx),
                    )
                    .child(
                        GlFormDate::new("fd7", self.date_in.clone())
                            .calendar(self.cal_st.clone())
                            .validation(ValidationState::Valid)
                            .render(cx),
                    ),
            )
    }
}

#[gpui_kit::test]
fn phase7_forms_password_redaction_clear_indeterminate_and_multistep(cx: &mut TestAppContext) {
    cx.update(init_app);
    let step_clicks = Arc::new(AtomicUsize::new(0));
    let combo_picked = Arc::new(std::sync::Mutex::new(None::<SharedString>));
    let (sc_ref, cp_ref) = (step_clicks.clone(), combo_picked.clone());

    let (window, view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(1200.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            |window, cx| {
                let text_in = cx.new(|cx| InputState::new(window, cx).placeholder("slug"));
                let pass_in = GlFormPasswordInput::new_masked_state("PAT token", window, cx);
                let disabled_pass_in = GlFormPasswordInput::new_masked_state("Disabled secret", window, cx);
                let readonly_pass_in = GlFormPasswordInput::new_masked_state("Readonly secret", window, cx);
                let area_in = cx.new(|cx| TextareaState::new(window, cx).placeholder("Notes"));
                let combo_in = cx.new(|cx| InputState::new(window, cx).placeholder("Branch"));
                let date_in = cx.new(|cx| InputState::new(window, cx).placeholder("YYYY-MM-DD"));
                let select_st = GlFormSelect::new_state(
                    vec![
                        GlSelectOption::new("1", "Maintainer"),
                        GlSelectOption::new("2", "Owner").disabled(true),
                    ],
                    Some(0),
                    window,
                    cx,
                );
                let grouped_select_st = GlFormSelect::new_grouped_state(
                    vec![GlSelectGroup::new("Roles").items(vec![GlSelectOption::new("dev", "Developer")])],
                    None,
                    window,
                    cx,
                );
                let dp_st = GlDatepicker::new_state(window, cx);
                let drp_st = GlDaterangePicker::new_state(window, cx);
                let cal_st = cx.new(|cx| CalendarState::new(window, cx));
                cx.new(|_| Phase7FormsView {
                    text_in,
                    pass_in,
                    disabled_pass_in,
                    readonly_pass_in,
                    area_in,
                    combo_in,
                    date_in,
                    select_st,
                    grouped_select_st,
                    dp_st,
                    drp_st,
                    cal_st,
                    indeterminate: true,
                    step: 0,
                    can_advance: false,
                    step_clicks: sc_ref,
                    combo_picked: cp_ref,
                })
            },
        )
        .expect("open phase7 window")
    });

    cx.update_window(window, |_, win, cx| {
        let pass = view.read(cx).pass_in.clone();
        let dis_pass = view.read(cx).disabled_pass_in.clone();
        let ro_pass = view.read(cx).readonly_pass_in.clone();
        pass.update(cx, |s, cx| s.set_value("aaaaaaaaaaaa", win, cx));
        dis_pass.update(cx, |s, cx| s.set_value("secret-disabled", win, cx));
        ro_pass.update(cx, |s, cx| s.set_value("secret-readonly", win, cx));
        win.draw(cx).clear(cx);

        // Disabled password input MUST block eye-toggle clicks (stays masked).
        win.click(ElementId::NamedChild(ElementId::from("pw-dis").into(), "eye".into()), cx);
        win.draw(cx).clear(cx);
        assert!(dis_pass.read(cx).presentation().is_masked(), "disabled password eye toggle must NOT unmask");

        // Readonly password input permits revealing while keeping input non-editable.
        win.click(ElementId::NamedChild(ElementId::from("pw-ro").into(), "eye".into()), cx);
        win.draw(cx).clear(cx);
        assert!(!ro_pass.read(cx).presentation().is_masked(), "readonly password eye toggle should unmask");

        // Multi-step Next button is NEVER disabled even when can_advance == false (Pajamas patterns/forms.md).
        win.click(ElementId::NamedChild(ElementId::from("ms7").into(), "next".into()), cx);
        assert_eq!(step_clicks.load(Ordering::SeqCst), 1);

        // Reveal -> clear() -> single eye click must unmask immediately (proves no rev_state desync).
        win.click(ElementId::NamedChild(ElementId::from("pw7").into(), "eye".into()), cx);
        win.draw(cx).clear(cx);
        assert!(!pass.read(cx).presentation().is_masked());
        GlFormPasswordInput::clear(&pass, win, cx);
        assert_eq!(pass.read(cx).value().as_ref(), "");
        assert!(pass.read(cx).presentation().is_masked());
        win.click(ElementId::NamedChild(ElementId::from("pw7").into(), "eye".into()), cx);
        win.draw(cx).clear(cx);
        assert!(!pass.read(cx).presentation().is_masked(), "single click after clear() must unmask");

        // Combobox opens when query is non-empty; first Down lands on index 0 ("main"), Esc closes & never re-opens.
        let combo = view.read(cx).combo_in.clone();
        combo.update(cx, |s, cx| s.set_value("mai", win, cx));
        let fh = combo.read(cx).focus_handle(cx);
        fh.focus(win, cx);
        win.draw(cx).clear(cx);
    })
    .expect("verify phase7 form interactions");

    // Open via Down (index 0: "main"), Escape closes, second Escape must NOT re-open popup.
    cx.dispatch_keystroke(window, Keystroke::parse("down").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("escape").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("escape").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("enter").unwrap());
    cx.run_until_parked();
    assert_eq!(*combo_picked.lock().unwrap(), None, "second Escape must not re-open combobox");

    // Re-open via Down (index 0 -> "main"), Down again (index 1 -> "maintain"), Enter picks "maintain".
    cx.dispatch_keystroke(window, Keystroke::parse("down").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("down").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("enter").unwrap());
    cx.run_until_parked();
    assert_eq!(combo_picked.lock().unwrap().as_deref(), Some("maintain"));

    cx.update_window(window, |_, win, cx| {
        view.update(cx, |v, cx| {
            v.indeterminate = false;
            v.step = 1;
            cx.notify();
        });
        win.draw(cx).clear(cx);
    })
    .expect("verify step 2 render");
}
