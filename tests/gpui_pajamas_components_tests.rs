use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use gpui_kit::{
    div, Context, FocusHandle, InteractiveElement as _, IntoElement, Keystroke,
    ParentElement as _, Render, Styled as _, TestAppContext, Window, WindowAppearance,
};

use gitlab_for_mac::gpui_app::{
    init_app,
    pajamas::{
        components::{
            GlAppearanceDropdown, GlAvatar, GlAvatarLabeled, GlAvatarLink, GlAvatarShape, GlAvatarSize, GlAvatarsInline,
            GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonGroup, GlButtonSize,
            GlButtonVariant, GlClearIconButton, GlClipboardButton, GlCloseButton,
            GlColorModeToggle, GlExperimentBadge, GlExperimentStage, GlLabel, GlLink,
            GlLinkVariant, GlSegmentedControl, GlSegmentedOption, GlSortDirection, GlSorting,
            GlToggle, GlToggleLabelPosition, GlToken, GlTokenSelector, GlTokenSelectorState,
            GlTokenVariant,
        },
        tokens::ActivePajamasTokens as _,
    },
    pajamas_theme::apply_theme_for_window,
};
use gitlab_for_mac::prefs::{Prefs, ThemePreference};

struct Phase3PrimitivesView {
    toggled: bool,
    seg_value: String,
    seg_focus: FocusHandle,
    toggle_focus: FocusHandle,
    tok_focus: FocusHandle,
    tok_added: Arc<AtomicUsize>,
    cmd_k_parent_hits: Arc<AtomicUsize>,
    disabled_opens: Arc<AtomicUsize>,
    unsafe_opens: Arc<AtomicUsize>,
}

impl Render for Phase3PrimitivesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let disabled_opens = self.disabled_opens.clone();
        let unsafe_opens = self.unsafe_opens.clone();
        let cmd_k_hits = self.cmd_k_parent_hits.clone();
        let tok_added = self.tok_added.clone();
        let view_seg = cx.entity().clone();
        let view_tog = cx.entity().clone();
        let mut tok_state = GlTokenSelectorState::default();
        tok_state.add_token("priority::1");
        tok_state.suggestions = vec!["backend".into(), "frontend".into()];

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_1()
            .on_key_down(move |ev: &gpui_kit::KeyDownEvent, _, _| {
                if ev.keystroke.modifiers.platform && ev.keystroke.key == "k" {
                    cmd_k_hits.fetch_add(1, Ordering::SeqCst);
                }
            })
            .child(
                GlButtonGroup::new()
                    .child(
                        GlButton::new("btn-confirm")
                            .label("Merge")
                            .category(GlButtonCategory::Primary)
                            .variant(GlButtonVariant::Confirm)
                            .size(GlButtonSize::Medium)
                            .render(cx),
                    )
                    .child(GlClipboardButton::new("btn-copy", "sha-123").render_interactive(window, cx))
                    .child(GlCloseButton::new("btn-close").render(cx))
                    .child(GlClearIconButton::new("btn-clear").render(cx))
                    .render(cx),
            )
            .child(GlSorting::new("sort-mrs", "Updated date").direction(GlSortDirection::Ascending).render(window, cx))
            .child(GlBadge::new("b1").label("Passed").icon("status_success").variant(GlBadgeVariant::Success).render(cx))
            .child(GlExperimentBadge::new("b2", GlExperimentStage::Beta).render(cx))
            .child(GlLabel::new("l1", "type::bug", "#DD2B0E").description("Defect report").render(cx))
            .child(GlLabel::new("l2", "frontend", "#428BCA").render(cx))
            .child(
                GlLink::new("disabled-link", "Disabled External")
                    .href("https://gitlab.example.com/blocked")
                    .disabled(true)
                    .open_with(move |_, _, _, _| {
                        disabled_opens.fetch_add(1, Ordering::SeqCst);
                    })
                    .render(cx),
            )
            .child(
                GlLink::new("unsafe-link", "Unsafe Scheme")
                    .href("javascript:alert(1)")
                    .variant(GlLinkVariant::Mention)
                    .open_with(move |_, _, _, _| {
                        unsafe_opens.fetch_add(1, Ordering::SeqCst);
                    })
                    .render(cx),
            )
            .child(GlAvatarLabeled::new(GlAvatar::new("alice").size(GlAvatarSize::Px24), "Alice").sub_label("@alice").render(None, cx))
            .child(GlAvatarLink::new("av-link", GlAvatar::new("proj").shape(GlAvatarShape::Rect)).render(None, cx))
            .child(
                GlAvatarsInline::new(vec![GlAvatar::new("a"), GlAvatar::new("b"), GlAvatar::new("c")])
                    .max_visible(2)
                    .render_expandable(None, window, cx),
            )
            .child(GlToken::new("t1", "author").variant(GlTokenVariant::SearchType).avatar(GlAvatar::new("alice")).render(cx))
            .child(
                GlTokenSelector::new("ts1", tok_state)
                    .focus_handle(self.tok_focus.clone())
                    .on_add(move |_, _, _| { tok_added.fetch_add(1, Ordering::SeqCst); })
                    .render_interactive(window, cx),
            )
            .child(
                GlSegmentedControl::new(
                    "seg1",
                    vec![GlSegmentedOption::new("all", "All"), GlSegmentedOption::new("open", "Open")],
                    self.seg_value.clone(),
                )
                .focus_handle(self.seg_focus.clone())
                .on_change(move |next, _, cx| {
                    let next = next.to_string();
                    view_seg.update(cx, |v, cx| { v.seg_value = next; cx.notify(); });
                })
                .render(cx),
            )
            .child(
                GlToggle::new("tog1", "Auto refresh", self.toggled)
                    .label_position(GlToggleLabelPosition::Left)
                    .help("Updates live")
                    .focus_handle(self.toggle_focus.clone())
                    .on_change(move |next, _, cx| {
                        view_tog.update(cx, |v, cx| { v.toggled = next; cx.notify(); });
                    })
                    .render(window, cx),
            )
            .child(GlColorModeToggle::new("theme-tog", false).render(cx))
            .child(GlAppearanceDropdown::new("theme-dd", ThemePreference::Auto).render(window, cx))
    }
}

#[gpui_kit::test]
fn phase3_primitives_render_and_auto_theme_tracks_window_appearance(cx: &mut TestAppContext) {
    cx.update(init_app);
    let disabled_opens = Arc::new(AtomicUsize::new(0));
    let unsafe_opens = Arc::new(AtomicUsize::new(0));
    let cmd_k_parent_hits = Arc::new(AtomicUsize::new(0));
    let tok_added = Arc::new(AtomicUsize::new(0));
    let (d_clone, u_clone, ck_clone, ta_clone) = (
        disabled_opens.clone(),
        unsafe_opens.clone(),
        cmd_k_parent_hits.clone(),
        tok_added.clone(),
    );

    let (view, cx) = cx.add_window_view(move |_, cx| Phase3PrimitivesView {
        toggled: false,
        seg_value: "all".into(),
        seg_focus: cx.focus_handle(),
        toggle_focus: cx.focus_handle(),
        tok_focus: cx.focus_handle(),
        tok_added: ta_clone,
        cmd_k_parent_hits: ck_clone,
        disabled_opens: d_clone,
        unsafe_opens: u_clone,
    });
    cx.run_until_parked();

    // GlTokenSelector must NOT hijack Cmd+K shortcuts (bubbles to parent).
    let win_handle = cx.update(|window, cx| {
        let fh = view.read(cx).tok_focus.clone();
        fh.focus(window, cx);
        window.draw(cx).clear(cx);
        window.window_handle()
    });
    cx.dispatch_keystroke(win_handle, Keystroke::parse("cmd-k").unwrap());
    cx.run_until_parked();
    assert_eq!(cmd_k_parent_hits.load(Ordering::SeqCst), 1);

    cx.update(|window, cx| {
        let fh = view.read(cx).seg_focus.clone();
        fh.focus(window, cx);
        window.draw(cx).clear(cx);
    });
    cx.dispatch_keystroke(win_handle, Keystroke::parse("right").unwrap());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.seg_value.clone()), "open");

    cx.update(|window, cx| {
        let fh = view.read(cx).toggle_focus.clone();
        fh.focus(window, cx);
        window.draw(cx).clear(cx);
    });
    cx.dispatch_keystroke(win_handle, Keystroke::parse("space").unwrap());
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.toggled));

    cx.update(|_, cx| {
        let auto_prefs = Prefs { theme_mode: Some("auto".into()), ..Prefs::default() };
        apply_theme_for_window(&auto_prefs, WindowAppearance::Light, cx);
        assert!(!cx.pajamas_is_dark());
        apply_theme_for_window(&auto_prefs, WindowAppearance::Dark, cx);
        assert!(cx.pajamas_is_dark());
    });

    assert_eq!(disabled_opens.load(Ordering::SeqCst), 0);
    assert_eq!(unsafe_opens.load(Ordering::SeqCst), 0);
}

struct Phase4MessagingView {
    alert_visible: bool,
    banner_visible: bool,
    expanded: bool,
    inf_bottom_hits: Arc<AtomicUsize>,
}

impl Render for Phase4MessagingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gitlab_for_mac::gpui_app::pajamas::{
            components::{
                GlAccordion, GlAccordionItem, GlAlert, GlAlertVariant, GlAttributeItem,
                GlAttributeList, GlBanner, GlBannerVariant, GlBroadcastMessage, GlBroadcastTheme,
                GlCard, GlEmptyState, GlEmptyStateMode, GlInfiniteScroll, GlMarkdown,
            },
            foundations::MarkdownScale,
        };
        let inf_hits = self.inf_bottom_hits.clone();
        let tall_list = div()
            .flex().flex_col().gap_1()
            .children((0..20).map(|i| div().h(gpui_kit::px(32.0)).child(format!("Item {i}"))));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                GlAlert::new("al1", "Pipeline failed")
                    .title("Error")
                    .variant(GlAlertVariant::Danger)
                    .sticky(true)
                    .visible(self.alert_visible)
                    .render(window, cx),
            )
            .child(
                GlBanner::new("bn1", "Try Pajamas", "Native design tokens", "Explore")
                    .variant(GlBannerVariant::Introduce)
                    .illustration("gitlab_logo")
                    .visible(self.banner_visible)
                    .render(cx),
            )
            .child(GlBroadcastMessage::new("bc1", "Maintenance window").theme(GlBroadcastTheme::Indigo).render(cx))
            .child(
                GlBroadcastMessage::new("bc2", "Floating notice")
                    .kind(gitlab_for_mac::gpui_app::pajamas::components::GlBroadcastType::Notification)
                    .dismissible(false)
                    .render(cx),
            )
            .child(
                GlCard::new()
                    .header("Card header")
                    .child(
                        GlAttributeList::new(vec![
                            GlAttributeItem::new("Author", "@alice").icon("user"),
                            GlAttributeItem::new("Milestone", "18.1"),
                        ])
                        .columns(2)
                        .render(cx),
                    )
                    .footer("Footer")
                    .render(cx),
            )
            .child(
                GlAccordion::new(vec![GlAccordionItem::new(
                    "acc1",
                    "Details",
                    self.expanded,
                    div().child("Body content"),
                )])
                .render(window, cx),
            )
            .child(
                GlEmptyState::new("es1", "No issues yet")
                    .description("Create one to get started.")
                    .illustration("empty-state/empty-issues-md")
                    .mode(GlEmptyStateMode::Compact)
                    .render(cx),
            )
            .child(
                GlMarkdown::new("md1", "**Bold** <details><summary>More</summary><kbd>K</kbd></details>")
                    .scale(MarkdownScale::Compact)
                    .offline_only(true)
                    .render(cx),
            )
            .child(
                GlInfiniteScroll::new("inf1", 20)
                    .total_items(100)
                    .max_height(120.0)
                    .content(tall_list)
                    .on_bottom_reached(move |_, _| { inf_hits.fetch_add(1, Ordering::SeqCst); })
                    .render(cx),
            )
    }
}

#[gpui_kit::test]
fn phase4_messaging_containers_and_unified_toast_render(cx: &mut TestAppContext) {
    use gpui_kit::{
        component::{notification::Notification, WindowExt as _},
        point, px, size, AppContext as _, Bounds, WindowBounds, WindowOptions,
    };
    use gitlab_for_mac::gpui_app::pajamas::components::{push_gl_toast, GlToast};

    cx.update(init_app);
    let inf_bottom_hits = Arc::new(AtomicUsize::new(0));
    let inf_clone = inf_bottom_hits.clone();
    let (window, view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1024.), px(768.)));
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |_, cx| {
                cx.new(|_| Phase4MessagingView {
                    alert_visible: true,
                    banner_visible: true,
                    expanded: false,
                    inf_bottom_hits: inf_clone,
                })
            },
        )
        .expect("open phase4 test window")
    });

    cx.update_window(window, |_, win, cx| {
        win.draw(cx).clear(cx);
        push_gl_toast(GlToast::success("Merged !42").title("Done"), win, cx);
        win.push_notification(Notification::info("Legacy notification shares same stack"), cx);
        view.update(cx, |v, cx| {
            v.alert_visible = false;
            v.banner_visible = false;
            v.expanded = true;
            cx.notify();
        });
        win.draw(cx).clear(cx);
    })
    .expect("draw phase4 window");
    cx.run_until_parked();
    // Bounded max_height(120) container with 640px tall content must NOT spuriously fire on_bottom_reached on frame 1.
    assert_eq!(inf_bottom_hits.load(Ordering::SeqCst), 0);
}
