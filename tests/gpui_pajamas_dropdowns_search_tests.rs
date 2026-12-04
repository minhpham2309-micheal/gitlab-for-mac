//! Headless GPUI integration tests for Phase 6 Dropdowns, Search boxes, and Filtered Search.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use gpui_kit::{
    component::input::InputState, div, point, px, size, AppContext as _, Bounds, Context, Entity,
    FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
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
        let disc_group = GlDisclosureDropdownGroup::new(vec![
            GlDisclosureDropdownItem::action("a1", "Edit", |_, _, _| {}).icon("pencil"),
            GlDisclosureDropdownItem::link("l1", "Docs", "https://docs.example.com/pajamas"),
        ])
        .name("Actions");

        let menu_items = vec![
            GlMenuItem::checkbox("c1", "Show drafts", true, |_, _, _| {}).shortcut("D"),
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
            .child(GlSearchBoxByType::new("sb6", self.search_input.clone()).render(cx))
            .child(
                GlSearchBoxByClick::new("sc6", self.click_input.clone())
                    .history(vec!["author=@alice".into()])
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
    let hit_ref = parent_escape_hit.clone();

    let (window, view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(800.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            |window, cx| {
                let listbox_state = cx.new(|_| {
                    let mut st = GlListboxState::multiple(vec![
                        GlListboxItem::new("bug", "Bug"),
                        GlListboxItem::new("feat", "Feature"),
                    ]);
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
                            .suggestions(vec![GlFilteredSearchSuggestion::new("@alice", "Alice")]),
                    ]);
                    fs.parse_query("author=@alice").unwrap();
                    fs.suggestions_open = true;
                    fs
                });
                let disclosure_focus = cx.focus_handle();
                cx.new(|_| Phase6ShowcaseView {
                    disclosure_open: true,
                    disclosure_focus,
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
    cx.dispatch_keystroke(window, gpui_kit::Keystroke::parse("escape").unwrap());
    cx.run_until_parked();
    assert!(!parent_escape_hit.load(Ordering::SeqCst));
    assert!(!cx.update_window(window, |_, _, cx| view.read(cx).disclosure_open).unwrap());

    // Listbox live search filters options.
    cx.update_window(window, |_, win, cx| {
        let search = view.read(cx).listbox_search.clone();
        search.update(cx, |s, cx| s.set_value("feat", win, cx));
        win.draw(cx).clear(cx);
        let filtered = view.read(cx).listbox_state.read(cx).filtered_flat();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].value.as_ref(), "feat");
    })
    .expect("verify listbox filter");
}
