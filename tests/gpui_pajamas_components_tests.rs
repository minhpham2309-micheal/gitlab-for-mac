use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use gpui_kit::{
    div, Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window,
    WindowAppearance,
};

use gitlab_for_mac::gpui_app::{
    init_app,
    pajamas::{
        components::{
            GlAvatar, GlAvatarLabeled, GlAvatarLink, GlAvatarShape, GlAvatarSize, GlAvatarsInline,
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
    disabled_opens: Arc<AtomicUsize>,
    unsafe_opens: Arc<AtomicUsize>,
}

impl Render for Phase3PrimitivesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let disabled_opens = self.disabled_opens.clone();
        let unsafe_opens = self.unsafe_opens.clone();
        let mut tok_state = GlTokenSelectorState::default();
        tok_state.add_token("priority::1");

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_1()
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
                    .child(GlClipboardButton::new("btn-copy", "sha-123").render(cx))
                    .child(GlCloseButton::new("btn-close").render(cx))
                    .child(GlClearIconButton::new("btn-clear").render(cx))
                    .render(cx),
            )
            .child(GlSorting::new("sort-mrs", "Updated date").direction(GlSortDirection::Ascending).render(window, cx))
            .child(GlBadge::new("b1").label("Passed").icon("status_success").variant(GlBadgeVariant::Success).render(cx))
            .child(GlExperimentBadge::new("b2", GlExperimentStage::Beta).render(cx))
            .child(GlLabel::new("l1", "type::bug", "#DD2B0E").render(cx))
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
            .child(GlAvatarsInline::new(vec![GlAvatar::new("a"), GlAvatar::new("b"), GlAvatar::new("c")]).max_visible(2).render(None, cx))
            .child(GlToken::new("t1", "author").variant(GlTokenVariant::SearchType).render(cx))
            .child(GlTokenSelector::new("ts1", tok_state).render(cx))
            .child(
                GlSegmentedControl::new(
                    "seg1",
                    vec![GlSegmentedOption::new("all", "All"), GlSegmentedOption::new("open", "Open")],
                    "all",
                )
                .render(cx),
            )
            .child(
                GlToggle::new("tog1", "Auto refresh", self.toggled)
                    .label_position(GlToggleLabelPosition::Left)
                    .help("Updates live")
                    .render(window, cx),
            )
            .child(GlColorModeToggle::new("theme-tog", ThemePreference::Auto).render(cx))
    }
}

#[gpui_kit::test]
fn phase3_primitives_render_and_auto_theme_tracks_window_appearance(cx: &mut TestAppContext) {
    cx.update(init_app);
    let disabled_opens = Arc::new(AtomicUsize::new(0));
    let unsafe_opens = Arc::new(AtomicUsize::new(0));
    let d_clone = disabled_opens.clone();
    let u_clone = unsafe_opens.clone();

    let (view, cx) = cx.add_window_view(move |_, _| Phase3PrimitivesView {
        toggled: false,
        disabled_opens: d_clone,
        unsafe_opens: u_clone,
    });
    cx.run_until_parked();

    view.update(cx, |v, cx| {
        v.toggled = true;
        cx.notify();
    });
    cx.run_until_parked();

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
}

impl Render for Phase4MessagingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gitlab_for_mac::gpui_app::pajamas::{
            components::{
                GlAccordion, GlAccordionItem, GlAlert, GlAlertVariant, GlAttributeItem,
                GlAttributeList, GlBanner, GlBannerVariant, GlBroadcastMessage, GlBroadcastTheme,
                GlCard, GlEmptyState, GlEmptyStateMode, GlMarkdown,
            },
            foundations::MarkdownScale,
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                GlAlert::new("al1", "Pipeline failed")
                    .title("Error")
                    .variant(GlAlertVariant::Danger)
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
                GlCard::new()
                    .header("Card header")
                    .child(GlAttributeList::new(vec![GlAttributeItem::new("Author", "@alice").icon("user")]).render(cx))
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
}
