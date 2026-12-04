use gpui_kit::WindowAppearance;

use crate::gpui_app::pajamas::components::{
    button::resolve_button_colors,
    label::{contrast_foreground_for_hex, parse_label_hex, split_scoped_label},
    segmented_control::{step_segmented_value, GlSegmentedControl, GlSegmentedOption},
    GlAvatar, GlAvatarsInline, GlBadgeVariant, GlButtonCategory, GlButtonVariant,
    GlSortDirection, GlTokenSelectorState,
};
use crate::gpui_app::pajamas_theme::resolve_theme_is_dark;
use crate::prefs::Prefs;

#[test]
fn scoped_label_parsing_and_wcag_contrast_solver() {
    assert_eq!(split_scoped_label("type::bug"), Some(("type", "bug")));
    assert_eq!(split_scoped_label("plain-label"), None);
    assert_eq!(split_scoped_label("::empty"), None);
    assert_eq!(parse_label_hex("#fff"), (255, 255, 255));
    assert_eq!(parse_label_hex("#1F75CB"), (0x1F, 0x75, 0xCB));
    // Dark background picks white text; bright yellow background picks dark charcoal text.
    assert_eq!(contrast_foreground_for_hex("#18171D"), 0xFFFFFF);
    assert_eq!(contrast_foreground_for_hex("#F7E68A"), 0x1F1E24);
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
    assert_ne!(confirm_dark.bg, danger_dark.bg);
    assert_ne!(GlBadgeVariant::Success.colors(true).bg, GlBadgeVariant::Danger.colors(true).bg);
    assert_eq!(GlSortDirection::Descending.toggled(), GlSortDirection::Ascending);

    let inline = GlAvatarsInline::new(vec![
        GlAvatar::new("alice"),
        GlAvatar::new("bob"),
        GlAvatar::new("carol"),
    ])
    .max_visible(2);
    assert_eq!(inline.overflow_count(), 1);
}
