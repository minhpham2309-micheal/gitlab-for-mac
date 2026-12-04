//! Headless GPUI integration tests for Phase 8 Tables, Infinite Scroll, Utilities & Directives.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use gpui_kit::{
    div, point, px, size, AppContext as _, Bounds, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, WindowBounds,
    WindowOptions,
};

use gitlab_for_mac::gpui_app::init_app;
use gitlab_for_mac::gpui_app::pajamas::components::{GlInfiniteScroll, GlModal};
use gitlab_for_mac::gpui_app::pajamas::directives::{
    safe_html_view, HoverLoadExt as _, OutsideClickExt as _, ResizeObserverExt as _,
    SafeLinkExt as _, WithGlModalTriggerExt as _, WithGlTooltipExt as _,
};
use gitlab_for_mac::gpui_app::pajamas::table::{
    GlTable, GlTableColumn, GlTableLite, GlTableRow, GlTableSelectionMode, GlTableState,
};
use gitlab_for_mac::gpui_app::pajamas::utilities::{
    GlFriendlyWrap, GlIntersectionObserver, GlIntersperse, GlSprintf, GlTruncate,
    GlTruncatePosition, GlTruncateText,
};

struct Phase8View {
    table_state: Entity<GlTableState>,
    resized: Arc<AtomicBool>,
    appeared: Arc<AtomicBool>,
}

impl Render for Phase8View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let resized = self.resized.clone();
        let appeared = self.appeared.clone();
        let cols = vec![GlTableColumn::new("k", "Key"), GlTableColumn::new("v", "Value")];
        let rows = vec![GlTableRow::new("r1", vec![("k".into(), "env".into()), ("v".into(), "prod".into())])];

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(GlTableLite::new("tl8", cols.clone(), rows.clone()).render(cx))
            .child(GlTableLite::new("tl8-stack", cols, rows).stacked(true).render(cx))
            .child(GlTable::new("t8", self.table_state.clone()).body_height(120.0).render(window, cx))
            .child(GlInfiniteScroll::new("inf8", 10).total_items(50).has_more(true).render(cx))
            .child(GlFriendlyWrap::new("group/sub_dir/file-name.rs").render())
            .child(
                GlIntersperse::new(vec![div().child("A").into_any_element(), div().child("B").into_any_element()])
                    .last_separator(" and ")
                    .render(),
            )
            .child(GlSprintf::new("Owner: %{user}").slot("user", div().child("@alice")).render())
            .child(GlTruncate::new("tr8", "very-long-branch-feature-name", 12).position(GlTruncatePosition::Middle).render(cx))
            .child(GlTruncateText::new("tt8", "a".repeat(220)).preview_chars(40).render(window, cx))
            .child(
                GlIntersectionObserver::new("io8")
                    .child(div().h(px(16.0)).child("Observed"))
                    .on_appear(move |_, _| appeared.store(true, Ordering::SeqCst))
                    .render(window, cx),
            )
            .child(
                div()
                    .id("dir8")
                    .h(px(24.0))
                    .gl_hover_load(50, |_| {})
                    .gl_outside_click(|_, _, _| {})
                    .gl_resize_observer(move |w, _, _, _| {
                        if w > 0.0 { resized.store(true, Ordering::SeqCst); }
                    })
                    .gl_safe_link("https://gitlab.example.com/docs")
                    .with_gl_tooltip("Directive tip")
                    .with_gl_modal_trigger(GlModal::new("Directive modal"))
                    .child("Directives host"),
            )
            .child(safe_html_view(
                "sh8",
                "<details><summary>Safe</summary><script>alert(1)</script><p>Body</p></details>",
            ))
    }
}

#[gpui_kit::test]
fn phase8_tables_sorting_selection_utilities_and_directives_render(cx: &mut TestAppContext) {
    cx.update(init_app);
    let resized = Arc::new(AtomicBool::new(false));
    let appeared = Arc::new(AtomicBool::new(false));
    let (r_ref, a_ref) = (resized.clone(), appeared.clone());

    let (window, view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            |_, cx| {
                let table_state = cx.new(|_| {
                    GlTableState::new(
                        vec![GlTableColumn::new("name", "Name").sortable(true)],
                        vec![
                            GlTableRow::new("2", vec![("name".into(), "Beta".into())]),
                            GlTableRow::new("1", vec![("name".into(), "Alpha".into())]),
                        ],
                    )
                    .selection_mode(GlTableSelectionMode::Multi)
                });
                cx.new(|_| Phase8View { table_state, resized: r_ref, appeared: a_ref })
            },
        )
        .expect("open phase8 window")
    });

    cx.update_window(window, |_, win, cx| {
        win.draw(cx).clear(cx);
        let st = view.read(cx).table_state.clone();
        st.update(cx, |s, cx| {
            s.toggle_sort("name");
            s.select_all();
            cx.notify();
        });
        assert_eq!(st.read(cx).sorted_indices(), vec![1, 0]);
        assert_eq!(st.read(cx).selected_ids.len(), 2);
        win.draw(cx).clear(cx);
    })
    .expect("verify phase8 render");

    assert!(resized.load(Ordering::SeqCst));
    assert!(appeared.load(Ordering::SeqCst));
}
