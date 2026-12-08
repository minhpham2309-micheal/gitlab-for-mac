//! Unit tests for WCAG 2.1 contrast across Light & Dark `PajamasTokens` and roving focus math.

use crate::gpui_app::pajamas::tokens::Rgba8;

use super::*;

#[test]
fn wcag_contrast_math_matches_reference_black_white_and_alpha_compositing() {
    let black = Rgba8::new(0, 0, 0, 255);
    let white = Rgba8::new(255, 255, 255, 255);
    assert!((wcag_contrast_ratio(black, white) - 21.0).abs() < 0.01);
    assert!((wcag_contrast_ratio(white, white) - 1.0).abs() < 0.001);

    // 50% black over white composites to ~mid-gray (#808080) -> contrast ~3.95:1 against white.
    let half_black = Rgba8::new(0, 0, 0, 128);
    let ratio = wcag_contrast_ratio(half_black, white);
    assert!(ratio > 3.5 && ratio < 4.5, "unexpected composited ratio: {ratio}");
}

#[test]
fn compiled_pajamas_light_and_dark_tokens_pass_wcag_aa_audit() {
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let rows = audit_pajamas_tokens(dark);
        assert!(!rows.is_empty());
        let failures: Vec<String> = rows
            .iter()
            .filter(|r| !r.passed)
            .map(|r| format!("{} ({:.2}:1 < {:.1}:1)", r.name, r.ratio, r.required.min_ratio()))
            .collect();
        assert!(
            failures.is_empty(),
            "Pajamas {mode} token contrast failures: {}",
            failures.join(", ")
        );
    }
}

#[test]
fn roving_focus_group_wraps_and_skips_disabled_items() {
    let group = RovingFocusGroup::new(RovingOrientation::Horizontal);
    let disabled = |i: usize| i == 1 || i == 3;
    assert_eq!(group.next_index(0, 5, RovingMove::Next, disabled), Some(2));
    assert_eq!(group.next_index(2, 5, RovingMove::Next, disabled), Some(4));
    assert_eq!(group.next_index(4, 5, RovingMove::Next, disabled), Some(0));
    assert_eq!(group.next_index(0, 5, RovingMove::Prev, disabled), Some(4));
    assert_eq!(group.next_index(0, 5, RovingMove::First, disabled), Some(0));
    assert_eq!(group.next_index(0, 5, RovingMove::Last, disabled), Some(4));

    let clamped = RovingFocusGroup::new(RovingOrientation::Vertical).wrap(false);
    assert_eq!(clamped.next_index(4, 5, RovingMove::Next, disabled), None);
    assert_eq!(clamped.next_index(0, 5, RovingMove::Prev, disabled), None);
    assert_eq!(ALL_A11Y_GUIDELINES.len(), 10);
}

#[test]
fn theme_sidebar_border_and_dark_status_icons_stay_visible() {
    use crate::gpui_app::pajamas::tokens::PajamasTokens;
    use crate::gpui_app::pajamas_theme::{pajamas_dark, pajamas_light, status_color};

    let light = pajamas_light();
    let dark = pajamas_dark();
    assert_ne!(light.sidebar_border, light.sidebar, "Light sidebar border must not blend into chrome_bg");
    assert_ne!(dark.sidebar_border, dark.sidebar, "Dark sidebar border must not blend into chrome_bg");
    assert_ne!(light.link_hover, light.link);
    assert_ne!(dark.link_active, dark.background);

    let to_rgba8 = |h: gpui_kit::Hsla| {
        let rgba: gpui_kit::Rgba = h.into();
        Rgba8::new(
            (rgba.r * 255.0).round() as u8,
            (rgba.g * 255.0).round() as u8,
            (rgba.b * 255.0).round() as u8,
            (rgba.a * 255.0).round() as u8,
        )
    };
    let dark_bg = PajamasTokens::DARK.bg_default;
    for status in ["success", "failed", "running", "pending", "created", "manual", "canceled", "skipped"] {
        let ratio = wcag_contrast_ratio(to_rgba8(status_color(status, true)), dark_bg);
        assert!(
            WcagLevel::AaLargeOrUi.meets(ratio),
            "Dark Mode status_color({status}) contrast {ratio:.2}:1 < 3.0:1 against canvas"
        );
    }
}
