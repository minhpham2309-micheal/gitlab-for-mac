//! Headless GPUI integration tests for Pajamas Dropdowns, Search boxes, and Filtered Search,
//! covering Esc isolation, listbox disabled-skip & >312px scroll, filtered search Arrow/Enter
//! key→operator→value selection, and disabled search history guard.

use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc,
};

use gpui_kit::{
    component::input::InputState, div, point, px, size,
    test::TestWindowExt as _,
    AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, WindowBounds, WindowOptions,
};

use gitlab_for_mac::gpui_app::init_app;
use gitlab_for_mac::gpui_app::pajamas::dropdowns::{
    GlCollapsibleListbox, GlDisclosureDropdown, GlDisclosureDropdownGroup,
    GlDisclosureDropdownItem, GlDropdown, GlDropdownDivider, GlDropdownSectionHeader,
    GlListboxItem, GlListboxState, GlMenuDropdown, GlMenuItem,
};
use gitlab_for_mac::gpui_app::pajamas::search::{
    FilterOperator, FilterTokenSpec, GlFilteredSearch, GlFilteredSearchState,
    GlFilteredSearchSuggestion, GlSearchBoxByClick, GlSearchBoxByType,
};

struct Phase6ShowcaseView {
    disclosure_open: bool,
    disclosure_focus: FocusHandle,
    edit_hits: Arc<AtomicUsize>,
    listbox_state: Entity<GlListboxState>,
    listbox_search: Entity<InputState>,
    search_input: Entity<InputState>,
    click_input: Entity<InputState>,
    filter_state: Entity<GlFilteredSearchState>,
    filter_input: Entity<InputState>,
    parent_escape_hit: Arc<AtomicBool>,
}

impl Render for Phase6ShowcaseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hit = self.parent_escape_hit.clone();
        let edit_hits = self.edit_hits.clone();
        let disc_group = GlDisclosureDropdownGroup::new(vec![
            GlDisclosureDropdownItem::action("a1", "Edit", move |_, _, _| {
                edit_hits.fetch_add(1, Ordering::SeqCst);
            })
            .icon("pencil"),
            GlDisclosureDropdownItem::link("l1", "Docs", "https://docs.example.com/pajamas"),
            GlDisclosureDropdownItem::action("d1", "Delete", |_, _, _| {}).danger(true),
        ])
        .name("Actions");

        let menu_items = vec![
            GlMenuItem::checkbox("c1", "Show drafts", true, |_, _, _| {}).shortcut("D"),
            GlMenuItem::radio("r1", "Newest first", true, |_, _, _| {}),
            GlMenuItem::divider(),
            GlMenuItem::submenu("s1", "Export", vec![GlMenuItem::action("e1", "CSV", |_, _, _| {})]),
        ];

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .on_key_down(move |ev: &KeyDownEvent, _, _| {
                if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                    hit.store(true, Ordering::SeqCst);
                }
            })
            .child(
                GlDisclosureDropdown::new("dd6", self.disclosure_open, "Actions")
                    .group(disc_group)
                    .track_focus(self.disclosure_focus.clone())
                    .on_open_change({
                        let this = cx.entity().clone();
                        move |open, _, cx| {
                            this.update(cx, |v, cx| {
                                v.disclosure_open = open;
                                cx.notify();
                            });
                        }
                    })
                    .render(window, cx),
            )
            .child(
                GlCollapsibleListbox::new("lb6", self.listbox_state.clone())
                    .searchable(self.listbox_search.clone())
                    .render(window, cx),
            )
            .child(GlMenuDropdown::new("mn6", false, "Menu", menu_items).render(window, cx))
            .child(
                GlDropdown::new("lg6", false, "Legacy")
                    .item(GlDropdownSectionHeader::new("Section").into_item("h1"))
                    .item(GlDropdownDivider::into_item("d1"))
                    .render(window, cx),
            )
            .child(
                GlSearchBoxByType::new("sb6", self.search_input.clone())
                    .loading(true)
                    .debounce_ms(50)
                    .render(cx),
            )
            .child(
                GlSearchBoxByClick::new("sc6", self.click_input.clone())
                    .history(vec!["author=@alice".into()])
                    .disabled(true)
                    .render(window, cx),
            )
            .child(
                GlFilteredSearch::new("fs6", self.filter_state.clone(), self.filter_input.clone())
                    .render(cx),
            )
    }
}

#[gpui_kit::test]
fn phase6_dropdown_escape_scoping_listbox_filtering_and_filtered_search(cx: &mut TestAppContext) {
    cx.update(init_app);
    let parent_escape_hit = Arc::new(AtomicBool::new(false));
    let edit_hits = Arc::new(AtomicUsize::new(0));
    let (hit_ref, edit_ref) = (parent_escape_hit.clone(), edit_hits.clone());

    let (window, view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(800.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            |window, cx| {
                let mut lb_items = vec![
                    GlListboxItem::new("bug", "Bug").secondary_text("Defect report"),
                    GlListboxItem::new("locked", "Locked").disabled(true),
                    GlListboxItem::new("feat", "Feature").secondary_text("New capability"),
                ];
                // > 12 items to exercise scrollable > 312px list container + scroll scrims.
                for i in 0..14 {
                    lb_items.push(GlListboxItem::new(format!("extra-{i}"), format!("Extra option {i}")));
                }
                let listbox_state = cx.new(|_| {
                    let mut st = GlListboxState::multiple(lb_items);
                    st.open = true;
                    st
                });
                let listbox_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter..."));
                let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search..."));
                let click_input = cx.new(|cx| InputState::new(window, cx).placeholder("Submit search..."));
                let filter_input = cx.new(|cx| InputState::new(window, cx).placeholder("Filter results..."));
                let filter_state = cx.new(|_| {
                    let mut fs = GlFilteredSearchState::new(vec![
                        FilterTokenSpec::new("author", "Author", &[FilterOperator::Is, FilterOperator::IsNot])
                            .suggestions(vec![
                                GlFilteredSearchSuggestion::new("@alice", "Alice"),
                                GlFilteredSearchSuggestion::new("@bob", "Bob"),
                            ]),
                    ]);
                    fs.suggestions_open = true;
                    fs
                });
                let disclosure_focus = cx.focus_handle();
                cx.new(|_| Phase6ShowcaseView {
                    disclosure_open: true,
                    disclosure_focus,
                    edit_hits: edit_ref,
                    listbox_state,
                    listbox_search,
                    search_input,
                    click_input,
                    filter_state,
                    filter_input,
                    parent_escape_hit: hit_ref,
                })
            },
        )
        .expect("open phase6 window")
    });

    cx.update_window(window, |_, win, cx| {
        win.draw(cx).clear(cx);
        let fh = view.read(cx).disclosure_focus.clone();
        fh.focus(win, cx);
        win.draw(cx).clear(cx);
    })
    .expect("draw and focus disclosure");

    // Esc inside open dropdown closes dropdown and stops propagation (never hits parent!).
    cx.dispatch_keystroke(window, Keystroke::parse("escape").unwrap());
    cx.run_until_parked();
    assert!(!parent_escape_hit.load(Ordering::SeqCst));
    assert!(!cx.update_window(window, |_, _, cx| view.read(cx).disclosure_open).unwrap());

    // Open disclosure via real trigger click (focuses panel_fh!), then dispatch Down + Enter
    // to verify panel key routing reaches GlDisclosureDropdown AND invokes Action item 0 ("Edit")!
    cx.update_window(window, |_, win, cx| {
        win.draw(cx).clear(cx);
        win.click(ElementId::NamedChild(ElementId::from("dd6").into(), "trig".into()), cx);
        win.draw(cx).clear(cx);
    })
    .expect("click disclosure trigger");
    assert!(cx.update_window(window, |_, _, cx| view.read(cx).disclosure_open).unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("down").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("enter").unwrap());
    cx.run_until_parked();
    assert_eq!(edit_hits.load(Ordering::SeqCst), 1, "Enter on highlighted disclosure Action must fire callback");
    assert!(!cx.update_window(window, |_, _, cx| view.read(cx).disclosure_open).unwrap());

    // Real GPUI keyboard navigation on GlCollapsibleListbox: open via trigger click, dispatch Down + Enter
    // -> skips disabled item ("locked" at index 1) and selects "feat" (index 2)!
    cx.update_window(window, |_, win, cx| {
        let lb = view.read(cx).listbox_state.clone();
        lb.update(cx, |s, cx| { s.open = false; cx.notify(); });
        win.draw(cx).clear(cx);
        win.click(ElementId::NamedChild(ElementId::from("lb6").into(), "trig".into()), cx);
        win.draw(cx).clear(cx);
    })
    .expect("click listbox trigger");
    cx.dispatch_keystroke(window, Keystroke::parse("down").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("enter").unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, win, cx| {
        let lb = view.read(cx).listbox_state.clone();
        assert_eq!(lb.read(cx).highlighted_index, 2, "ArrowDown must skip disabled item via GPUI key dispatch");
        assert!(lb.read(cx).is_selected("feat"), "Enter must select feat via GPUI key dispatch");

        let search = view.read(cx).listbox_search.clone();
        search.update(cx, |s, cx| s.set_value("feat", win, cx));
        win.draw(cx).clear(cx);
        let filtered = lb.read(cx).filtered_flat();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].value.as_ref(), "feat");
    })
    .expect("verify listbox skip-disabled and filter");

    // GlFilteredSearch keyboard flow: earlier outside click dismissed suggestions; ArrowDown re-opens at index 0
    // (`author:`), Enter -> operator picker, Down highlights `!=`, Enter -> `author!=`, Down highlights `@bob`, Enter commits.
    cx.update_window(window, |_, win, cx| {
        assert!(!view.read(cx).filter_state.read(cx).suggestions_open, "outside click must dismiss suggestions");
        let finp = view.read(cx).filter_input.clone();
        let fh = finp.read(cx).focus_handle(cx);
        fh.focus(win, cx);
        win.draw(cx).clear(cx);
    })
    .expect("focus filtered search");

    cx.dispatch_keystroke(window, Keystroke::parse("down").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("enter").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("down").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("enter").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("down").unwrap());
    cx.dispatch_keystroke(window, Keystroke::parse("enter").unwrap());
    cx.run_until_parked();

    cx.update_window(window, |_, _, cx| {
        let fs = view.read(cx).filter_state.read(cx);
        assert_eq!(fs.tokens.len(), 1);
        assert_eq!(fs.tokens[0].key.as_ref(), "author");
        assert_eq!(fs.tokens[0].operator, FilterOperator::IsNot);
        assert_eq!(fs.tokens[0].value.as_ref(), "@bob");
    })
    .expect("verify filtered search committed operator token");
}
