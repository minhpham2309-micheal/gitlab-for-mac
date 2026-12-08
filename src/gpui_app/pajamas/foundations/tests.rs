use gpui_kit::{div, px, AssetSource as _, FontWeight};

use crate::gpui_app::assets::{
    GlabAssets, PAJAMAS_ASSETS_BLOB, PAJAMAS_ASSETS_INDEX, PAJAMAS_FILE_ICON_NAMES,
    PAJAMAS_ICON_NAMES, PAJAMAS_ILLUSTRATION_NAMES, PAJAMAS_LOGO_ENTRIES,
};
use crate::gpui_app::pajamas::foundations::{
    all_file_icon_names, all_icon_names, all_illustration_names, all_logo_entries,
    concentric_inner_radius, resolve_file_icon, BorderRadius, BorderWidth, Breakpoint, FocusRing,
    FontWeightToken, GlFileIcon, GlIcon, GlIconSize, GlIconVariant, GlIllustration,
    GlIllustrationSize, GlLogo, GlLogoVariant, HeadingLevel, MarkdownScale,
    PajamasStyledExt as _, ShadowLevel, SpacingScale, TypeScale, ZIndex,
};
use crate::gpui_app::pajamas::tokens::{
    lookup_token, token_color, ALL_TOKENS, DARK_TOKEN_COUNT, LIGHT_TOKEN_COUNT, PajamasTokens,
};
use crate::gpui_app::pajamas_theme::{pajamas_dark, pajamas_light, status_badge_palette};

#[test]
fn compiled_light_and_dark_tokens_exceed_1100_and_resolve() {
    const { assert!(LIGHT_TOKEN_COUNT >= 1100) };
    const { assert!(LIGHT_TOKEN_COUNT == DARK_TOKEN_COUNT) };
    assert_eq!(ALL_TOKENS.len(), LIGHT_TOKEN_COUNT);

    let bg = lookup_token("background.color.default").expect("bg default token");
    assert_eq!(bg.light_raw, "#fff");
    assert_eq!(bg.dark_raw, "#18171d");
    assert!(token_color("application-chrome.background.color", true).is_some());
    assert!(token_color("application-chrome.background.color", false).is_some());
    assert_ne!(PajamasTokens::LIGHT.bg_default, PajamasTokens::DARK.bg_default);
}

#[test]
fn all_511_icons_load_valid_sanitized_utf8_svg() {
    assert_eq!(all_icon_names().len(), 511);
    for name in PAJAMAS_ICON_NAMES {
        let path = GlIcon::new(*name).asset_path();
        let bytes = GlabAssets
            .load(path.as_ref())
            .expect("asset source load")
            .unwrap_or_else(|| panic!("missing icon asset {path}"));
        let text = std::str::from_utf8(&bytes).unwrap_or_else(|_| panic!("non-utf8 {path}"));
        let lower = text.to_ascii_lowercase();
        assert!(lower.contains("<svg"), "missing <svg in {path}");
        assert!(!lower.contains("<script"), "forbidden <script in {path}");
        assert!(!lower.contains("href=\"http"), "forbidden external href in {path}");
    }
}

#[test]
fn all_253_light_and_dark_illustrations_have_zero_unresolved_css_vars() {
    assert_eq!(all_illustration_names().len(), 253);
    for name in PAJAMAS_ILLUSTRATION_NAMES {
        for dark in [false, true] {
            let path = GlIllustration::new(*name).asset_path(dark);
            let bytes = GlabAssets
                .load(path.as_ref())
                .expect("asset source load")
                .unwrap_or_else(|| panic!("missing illustration {path}"));
            let text = std::str::from_utf8(&bytes).unwrap_or_else(|_| panic!("non-utf8 {path}"));
            let lower = text.to_ascii_lowercase();
            assert!(lower.contains("<svg"), "missing <svg in {path}");
            assert!(
                !text.contains("var(--gl-illustration-"),
                "unresolved CSS variable in {path}"
            );
            assert!(!lower.contains("<script"), "forbidden <script in {path}");
            assert!(!lower.contains("href=\"http"), "forbidden external href in {path}");
        }
    }
    // Verify compressed blob stays lean (well under 1.5 MB).
    assert!(
        PAJAMAS_ASSETS_BLOB.len() < 1_500_000,
        "compressed pajamas asset blob unexpectedly large: {} bytes",
        PAJAMAS_ASSETS_BLOB.len()
    );
    assert_eq!(PAJAMAS_ASSETS_INDEX.len(), 511 + 253 * 2 + 188 + 2);
}

#[test]
fn all_188_file_icons_and_extension_resolver_work() {
    assert_eq!(all_file_icon_names().len(), 188);
    assert_eq!(PAJAMAS_FILE_ICON_NAMES.len(), 188);
    assert_eq!(resolve_file_icon("src/main.rs"), "rust");
    assert_eq!(resolve_file_icon("Cargo.toml"), "settings");
    assert_eq!(resolve_file_icon("README.md"), "readme");
    assert_eq!(resolve_file_icon("docs/guide.md"), "markdown");
    assert_eq!(resolve_file_icon("build.gradle.kts"), "gradle");
    assert_eq!(resolve_file_icon("unknown.nevermatchedext"), "document");

    for id in PAJAMAS_FILE_ICON_NAMES {
        let path = GlFileIcon::by_id(*id).asset_path();
        let bytes = GlabAssets.load(path.as_ref()).expect("load").expect("present");
        let text = std::str::from_utf8(&bytes).expect("utf8");
        assert!(text.contains("<svg"), "invalid file icon {path}");
    }
}

#[test]
fn logos_typography_spacing_elevation_and_theme_derive_from_tokens() {
    assert_eq!(all_logo_entries().len(), 124);
    assert_eq!(PAJAMAS_LOGO_ENTRIES.len(), 124);
    assert_eq!(GlLogo::gitlab().size(32.0).clearspace_px(), gpui_kit::px(8.0));
    let _ = GlLogo::named("rust").variant(GlLogoVariant::FullColor).build_for_mode(true);
    let _ = GlLogo::gitlab().variant(GlLogoVariant::Monochrome).build_for_mode(false);

    assert_eq!(SpacingScale::all_steps().len(), 32);
    assert_eq!(SpacingScale::step_px("5"), Some(gpui_kit::px(16.0)));
    assert_eq!(Breakpoint::from_width(1280.0), Breakpoint::Xl);
    assert_eq!(Breakpoint::from_width(800.0), Breakpoint::Md);
    assert_eq!(concentric_inner_radius(BorderRadius::Xl, 4.0), gpui_kit::px(8.0));
    assert_eq!(ZIndex::compiled_layers().len(), 7);
    assert!(!ShadowLevel::Md.box_shadows(true).is_empty());
    let ring_shadows = FocusRing::shadows(false);
    assert_eq!(ring_shadows.len(), 2);
    assert_eq!(ring_shadows[0].spread_radius, px(3.0), "outer 3px ring must paint first");
    assert_eq!(ring_shadows[0].color, FocusRing::outer_color(false));
    assert_eq!(ring_shadows[1].spread_radius, px(1.0), "inner 1px ring must paint on top");
    assert_eq!(ring_shadows[1].color, FocusRing::inner_color(false));

    assert_eq!(FontWeightToken::Normal.weight(), FontWeight::NORMAL);
    assert_eq!(FontWeightToken::Medium.weight(), FontWeight::MEDIUM);
    assert_eq!(FontWeightToken::Semibold.weight(), FontWeight::MEDIUM);
    assert_eq!(FontWeightToken::Bold.weight(), FontWeight::SEMIBOLD);
    assert_eq!(HeadingLevel::Display.scale(), TypeScale::S800);
    assert_eq!(HeadingLevel::Display.line_height_multiplier(), 1.125);
    assert_eq!(HeadingLevel::Display.margin_bottom_px(), 24.0);
    assert_eq!(HeadingLevel::Display.letter_spacing_em(), Some(-0.01));
    assert_eq!(HeadingLevel::H3.letter_spacing_em(), None);
    assert!(HeadingLevel::Display.dynamic_px(1200.0) > HeadingLevel::Display.dynamic_px(768.0));

    assert!(TypeScale::S700.dynamic_px(1200.0) > TypeScale::S700.dynamic_px(768.0));
    assert_eq!(MarkdownScale::Standard.heading_px(HeadingLevel::H1), 28.0);
    assert_eq!(MarkdownScale::Compact.body_px(), 14.0);

    let _ = div()
        .gl_surface_card(true)
        .gl_p(SpacingScale::S4)
        .gl_border(BorderWidth::W1, true)
        .gl_shadow(ShadowLevel::Sm, true)
        .gl_focus_ring(true);
    let _ = GlIcon::new("tanuki").size(GlIconSize::Px24).variant(GlIconVariant::Info).into_svg(true);
    let _ = GlIllustration::new("gitlab_logo").size(GlIllustrationSize::Sm).build_for_mode(false);
    let _ = GlFileIcon::for_path("src/lib.rs").size(16.0).build();

    assert_ne!(pajamas_dark().background, pajamas_light().background);
    let ok_dark = status_badge_palette("success", true);
    let ok_light = status_badge_palette("success", false);
    assert_ne!(ok_dark.bg, ok_light.bg);
    assert_eq!(status_badge_palette("pending", true).icon, PajamasTokens::DARK.status_warning_icon.hsla());
    assert_eq!(status_badge_palette("created", true).icon, PajamasTokens::DARK.status_neutral_icon.hsla());
}

#[test]
fn all_component_and_source_token_lookups_resolve_with_zero_phantom_keys() {
    use crate::gpui_app::pajamas::components::{
        button::resolve_button_colors, GlAlertVariant, GlBadgeVariant, GlBroadcastTheme,
        GlButtonCategory, GlButtonVariant, NavItemColors,
    };
    use crate::gpui_app::pajamas::dropdowns::GlDropdownColors;
    use crate::gpui_app::pajamas::forms::FormControlColors;
    use crate::gpui_app::pajamas::table::GlTableColors;

    for dark in [false, true] {
        let _ = NavItemColors::resolve(dark);
        let _ = GlDropdownColors::resolve(dark);
        let _ = GlTableColors::resolve(dark);
        let _ = FormControlColors::resolve(dark);
        for theme in GlBroadcastTheme::ALL {
            let _ = theme.colors(dark);
            let _ = theme.icon_color(dark);
        }
        for variant in [
            GlAlertVariant::Info, GlAlertVariant::Warning, GlAlertVariant::Danger,
            GlAlertVariant::Success, GlAlertVariant::Tip,
        ] {
            let _ = variant.colors(dark);
            let _ = variant.title_color(dark);
        }
        for variant in [
            GlBadgeVariant::Neutral, GlBadgeVariant::Info, GlBadgeVariant::Success,
            GlBadgeVariant::Warning, GlBadgeVariant::Danger, GlBadgeVariant::Tier,
        ] {
            let _ = variant.colors(dark);
        }
        for cat in [GlButtonCategory::Primary, GlButtonCategory::Secondary, GlButtonCategory::Tertiary] {
            for var in [
                GlButtonVariant::Default, GlButtonVariant::Confirm, GlButtonVariant::Danger,
                GlButtonVariant::Dashed, GlButtonVariant::Link, GlButtonVariant::Reset,
            ] {
                for selected in [false, true] {
                    let _ = resolve_button_colors(cat, var, selected, dark);
                }
            }
        }
    }
}
