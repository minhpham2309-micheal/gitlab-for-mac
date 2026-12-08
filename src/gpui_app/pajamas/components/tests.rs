use gpui_kit::{px, WindowAppearance};

use crate::gpui_app::avatar::{avatar_size_sm, rect_avatar_radius};
use crate::gpui_app::pajamas::components::{
    button_colors::{resolve_button_colors, resolve_disabled_button_colors},
    label::{contrast_foreground_for_hex, parse_label_hex, split_scoped_label},
    segmented_control::{step_segmented_value, GlSegmentedControl, GlSegmentedOption},
    GlAvatar, GlAvatarSize, GlAvatarsInline, GlBadgeVariant, GlButtonCategory, GlButtonVariant,
    GlExperimentStage, GlSortDirection, GlTokenSelectorState,
};
use crate::gpui_app::pajamas_theme::resolve_theme_is_dark;
use crate::prefs::Prefs;

#[test]
fn scoped_label_parsing_and_wcag_contrast_solver() {
    assert_eq!(split_scoped_label("type::bug"), Some(("type", "bug")));
    assert_eq!(split_scoped_label("group::code::review"), Some(("group::code", "review")));
    assert_eq!(split_scoped_label("plain-label"), None);
    assert_eq!(split_scoped_label("::empty"), None);
    assert_eq!(split_scoped_label("trailing::"), None);
    assert_eq!(parse_label_hex("#fff"), (255, 255, 255));
    assert_eq!(parse_label_hex("#1F75CB"), (0x1F, 0x75, 0xCB));
    // Non-ASCII 3-byte and 6-byte UTF-8 inputs must never panic on byte slicing.
    assert_eq!(parse_label_hex("#€"), (0x66, 0x66, 0x66));
    assert_eq!(parse_label_hex("#café!"), (0x66, 0x66, 0x66));
    // Dark background picks white text; bright yellow background picks Pajamas label.light.text.color (#18171D).
    assert_eq!(contrast_foreground_for_hex("#18171D"), 0xFFFFFF);
    assert_eq!(contrast_foreground_for_hex("#F7E68A"), 0x18171D);
    assert_eq!(GlExperimentStage::default(), GlExperimentStage::Experiment);
}

#[test]
fn theme_preference_auto_resolves_from_window_appearance() {
    let auto_prefs = Prefs { theme_mode: Some("auto".into()), ..Prefs::default() };
    assert!(!resolve_theme_is_dark(&auto_prefs, Some(WindowAppearance::Light)));
    assert!(!resolve_theme_is_dark(&auto_prefs, Some(WindowAppearance::VibrantLight)));
    assert!(resolve_theme_is_dark(&auto_prefs, Some(WindowAppearance::Dark)));
    assert!(resolve_theme_is_dark(&auto_prefs, Some(WindowAppearance::VibrantDark)));

    let light_prefs = Prefs { theme_mode: Some("light".into()), ..Prefs::default() };
    assert!(!resolve_theme_is_dark(&light_prefs, Some(WindowAppearance::Dark)));
}

#[test]
fn token_selector_segmented_control_and_button_badge_tokens() {
    let mut state = GlTokenSelectorState {
        suggestions: vec!["bug".into(), "backend".into(), "frontend".into()],
        ..Default::default()
    };
    assert!(state.add_token("bug"));
    assert!(!state.add_token("bug"));
    state.query = "end".into();
    assert_eq!(state.matching_suggestions(), vec!["backend", "frontend"]);
    assert_eq!(state.handle_backspace(), None);
    assert_eq!(state.query, "en");
    state.query.clear();
    assert_eq!(state.handle_backspace().as_deref(), Some("bug"));

    let opts = vec![
        GlSegmentedOption::new("a", "A"),
        GlSegmentedOption::new("b", "B").disabled(true),
        GlSegmentedOption::new("c", "C"),
    ];
    let seg = GlSegmentedControl::new("seg", opts.clone(), "b");
    assert_eq!(seg.active_value(), Some("a"));
    assert_eq!(step_segmented_value(&opts, "a", 1).as_deref(), Some("c"));
    assert_eq!(step_segmented_value(&opts, "a", -1).as_deref(), Some("c"));

    let confirm_dark = resolve_button_colors(GlButtonCategory::Primary, GlButtonVariant::Confirm, false, true);
    let danger_dark = resolve_button_colors(GlButtonCategory::Primary, GlButtonVariant::Danger, false, true);
    let selected_dark = resolve_button_colors(GlButtonCategory::Primary, GlButtonVariant::Default, true, true);
    let disabled_dark = resolve_disabled_button_colors(GlButtonCategory::Primary, GlButtonVariant::Default, true);
    let disabled_tertiary = resolve_disabled_button_colors(GlButtonCategory::Tertiary, GlButtonVariant::Default, false);
    let link_light = resolve_button_colors(GlButtonCategory::Tertiary, GlButtonVariant::Link, false, false);
    assert_ne!(confirm_dark.bg, danger_dark.bg);
    assert_ne!(selected_dark.bg, disabled_dark.bg);
    assert_eq!(disabled_tertiary.bg.a, 0.0);
    assert_eq!(disabled_tertiary.border.a, 0.0);
    assert_eq!(link_light.bg.a, 0.0);
    assert_ne!(GlBadgeVariant::Success.colors(true).bg, GlBadgeVariant::Danger.colors(true).bg);
    assert_ne!(GlBadgeVariant::Info.colors(false).border_hover, GlBadgeVariant::Warning.colors(false).border_hover);
    assert_eq!(GlSortDirection::Descending.toggled(), GlSortDirection::Ascending);

    assert_eq!(avatar_size_sm(), px(24.0));
    assert_eq!(rect_avatar_radius(px(32.0)), px(4.0));
    assert_eq!(rect_avatar_radius(px(48.0)), px(8.0));
    assert_eq!(rect_avatar_radius(px(64.0)), px(8.0));
    assert_eq!(
        [GlAvatarSize::Px16, GlAvatarSize::Px24, GlAvatarSize::Px32, GlAvatarSize::Px48, GlAvatarSize::Px64, GlAvatarSize::Px96]
            .map(GlAvatarSize::raw_px),
        [16.0, 24.0, 32.0, 48.0, 64.0, 96.0]
    );

    let inline = GlAvatarsInline::new(vec![
        GlAvatar::new("alice"),
        GlAvatar::new("bob"),
        GlAvatar::new("carol"),
    ])
    .max_visible(2);
    assert_eq!(inline.overflow_count(), 1);
}

#[test]
fn phase4_accordion_broadcast_and_ammonia_markdown_security() {
    use crate::gpui_app::pajamas::components::{
        extract_all_image_sources, sanitize_gitlab_html, sanitize_markdown_source,
        GlAccordionMode, GlAccordionState, GlBroadcastTheme,
    };

    let mut single = GlAccordionState::new(GlAccordionMode::Single);
    assert!(single.toggle("a"));
    assert!(single.toggle("b"));
    assert!(!single.is_open("a") && single.is_open("b"));

    let mut multi = GlAccordionState::new(GlAccordionMode::Multi);
    assert!(multi.toggle("a"));
    assert!(multi.toggle("b"));
    assert!(multi.is_open("a") && multi.is_open("b"));

    assert_eq!(GlBroadcastTheme::ALL.len(), 10);
    for dark in [false, true] {
        for theme in GlBroadcastTheme::ALL {
            let _ = theme.colors(dark);
            let _ = theme.icon_color(dark);
        }
    }

    let safe_in = "<details><summary>Info</summary><table><tr><td><kbd>⌘K</kbd></td></tr></table></details>";
    let clean = sanitize_gitlab_html(safe_in);
    assert!(clean.contains("<details>") && clean.contains("<table>") && clean.contains("<kbd>"));

    let evil = r#"<script>alert(1)</script><a href="javascript:alert(2)">x</a><img src="http://169.254.169.254/latest/meta-data" onerror="x()"><img src="https://cdn.example.com/ok.png">"#;
    let stripped = sanitize_gitlab_html(evil);
    assert!(!stripped.contains("<script"));
    assert!(!stripped.contains("javascript:"));
    assert!(!stripped.contains("169.254.169.254"));
    assert!(!stripped.contains("onerror"));
    assert!(stripped.contains("https://cdn.example.com/ok.png"));

    // Preserve Markdown blockquotes & fenced blocks verbatim.
    let md = "> quoted line\n```html\n<script>literal</script>\n```\n<img src=\"http://127.0.0.1/x.png\">\n";
    let md_clean = sanitize_markdown_source(md);
    assert!(md_clean.starts_with("> quoted line\n"));
    assert!(md_clean.contains("<script>literal</script>"));
    assert!(!md_clean.contains("127.0.0.1"));

    let srcs = extract_all_image_sources("![a](https://cdn.example.com/1.png) <img src=\"/uploads/abc/2.png\">");
    assert_eq!(srcs, vec!["https://cdn.example.com/1.png", "/uploads/abc/2.png"]);
}
