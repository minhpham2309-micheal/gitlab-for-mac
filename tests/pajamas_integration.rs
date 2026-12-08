//! Phase 14 end-to-end Pajamas Design System integration verification suite.
//!
//! Asserts token parity, offline compressed asset loading, WCAG 2.1 AA contrast,
//! HTML/URL/confirm/secret security invariants, backwards-compatible upgrade defaults,
//! and complete catalog/module coverage.

use gpui_kit::AssetSource as _;

use gitlab_for_mac::gitlab::api_filters::{build_issues_page_path, IssueListQuery, MrFilterParams};
use gitlab_for_mac::gpui_app::assets::GlabAssets;
use gitlab_for_mac::gpui_app::pajamas::a11y::{audit_pajamas_tokens, ALL_A11Y_GUIDELINES};
use gitlab_for_mac::gpui_app::pajamas::animated_icons::ALL_ANIMATED_ICON_NAMES;
use gitlab_for_mac::gpui_app::pajamas::charts::DataVizPalette;
use gitlab_for_mac::gpui_app::pajamas::directives::sanitize_rich_html;
use gitlab_for_mac::gpui_app::pajamas::foundations::{
    all_file_icon_names, all_icon_names, all_illustration_names, all_logo_entries,
    error_illustration_for_message, illustration::illustration_asset_path, resolve_file_icon,
    ALL_ERROR_ILLUSTRATIONS,
};
use gitlab_for_mac::gpui_app::pajamas::patterns::{
    evaluate_guarded_confirm, ConfirmOutcome, DestructiveConfirmSpec, DestructiveConfirmTier,
    EmptyStatePreset, ObfuscatedSecretState, ALL_PATTERN_NAMES,
};
use gitlab_for_mac::gpui_app::pajamas::tokens::{lookup_token, token_rgba, ALL_TOKENS};
use gitlab_for_mac::gpui_app::safe_url::validate_open_url;
use gitlab_for_mac::gpui_app::screens::pajamas_catalog::CatalogSection;
use gitlab_for_mac::prefs::{MotionMode, Prefs, SpinnerStyle, ThemePreference};

#[test]
fn pajamas_compiled_tokens_assets_and_registries_meet_100_percent_contract() {
    assert_eq!(ALL_TOKENS.len(), 1_120);
    assert!(lookup_token("background.color.default").is_some());
    assert!(lookup_token("text.color.default").is_some());
    assert_eq!(DataVizPalette::compiled_token_count(false), 55);
    assert_eq!(DataVizPalette::compiled_token_count(true), 55);

    assert_eq!(all_icon_names().len(), 511);
    assert_eq!(all_illustration_names().len(), 253);
    assert_eq!(all_file_icon_names().len(), 188);
    assert_eq!(all_logo_entries().len(), 124);
    assert_eq!(ALL_ANIMATED_ICON_NAMES.len(), 13);
    assert!(ALL_PATTERN_NAMES.len() >= 29);
    assert_eq!(ALL_A11Y_GUIDELINES.len(), 10);
    assert_eq!(CatalogSection::ALL.len(), 13);

    // Offline compressed SVGs decompress cleanly for icons, Light/Dark illustrations, and file icons.
    let icon_bytes = GlabAssets.load("pajamas/icons/tanuki.svg").unwrap().expect("tanuki icon");
    assert!(std::str::from_utf8(&icon_bytes).unwrap().contains("<svg"));

    let screen_ills = [
        "empty-state/empty-projects-md",
        "empty-state/empty-projects-starred-md",
        "empty-state/empty-groups-md",
        "empty-state/empty-subgroup-md",
        "empty-state/empty-artifacts-sm",
        "empty-state/empty-snippets-md",
        "empty-state/empty-search-md",
        "empty-state/empty-merge-requests-md",
        "empty-state/empty-issues-md",
        "empty-state/empty-issues-add-md",
        "empty-state/empty-commit-md",
        "empty-state/empty-package-md",
        "empty-state/empty-pipeline-md",
        "empty-state/empty-job-not-triggered-md",
        "empty-state/empty-chart-md",
        "empty-state/empty-schedule-md",
        "empty-state/empty-cloud-md",
        "empty-state/empty-activity-md",
        "empty-state/empty-friends-md",
        "empty-state/empty-labels-add-md",
        "empty-state/empty-labels-md",
        "empty-state/empty-labels-starred-md",
        "empty-todos-md",
        "empty-todos-all-done-md",
    ];
    for ill in screen_ills
        .into_iter()
        .chain(ALL_ERROR_ILLUSTRATIONS.iter().copied())
        .chain(EmptyStatePreset::ALL.into_iter().map(|p| p.illustration_name()))
    {
        for dark in [false, true] {
            let p = illustration_asset_path(ill, dark);
            let bytes = GlabAssets.load(p.as_ref()).unwrap().unwrap_or_else(|| panic!("missing {p}"));
            assert!(std::str::from_utf8(&bytes).unwrap().contains("<svg"), "invalid svg for {p}");
        }
    }
    assert_eq!(error_illustration_for_message("HTTP 404 Not Found"), "error/error-404-lg");
    assert_eq!(error_illustration_for_message("HTTP 503 Service Unavailable"), "error/error-503-lg");

    let rust_icon = resolve_file_icon("src/main.rs");
    let file_bytes = GlabAssets.load(&format!("pajamas/file_icons/{rust_icon}.svg")).unwrap().expect("file icon");
    assert!(std::str::from_utf8(&file_bytes).unwrap().contains("<svg"));
}

#[test]
fn pajamas_wcag_aa_contrast_passes_for_both_light_and_dark() {
    for dark in [false, true] {
        let rows = audit_pajamas_tokens(dark);
        assert!(rows.len() >= 46, "expected >=46 audited contrast pairs, got {}", rows.len());
        for row in rows {
            assert!(
                row.passed,
                "WCAG failure in dark={dark}: {} got {:.2}:1 < {:.1}:1",
                row.name,
                row.ratio,
                row.required.min_ratio()
            );
        }
    }
}

#[test]
fn pajamas_security_and_upgrade_compatibility_invariants_hold() {
    // 1. HTML sanitization blocks XSS while preserving GitLab-safe markup.
    let cleaned = sanitize_rich_html(
        "<details><summary>Info</summary><p onclick=\"evil()\">Safe</p><script>alert(1)</script><iframe src=\"https://x.example.test\"></iframe></details>",
    );
    assert!(cleaned.contains("<details>") && cleaned.contains("Safe"));
    assert!(!cleaned.contains("<script") && !cleaned.contains("<iframe") && !cleaned.contains("onclick"));

    // 2. Safe URL guard blocks javascript: and file: schemes.
    assert!(validate_open_url("https://gitlab.example.com/org/repo").is_ok());
    assert!(validate_open_url("javascript:alert(1)").is_err());
    assert!(validate_open_url("file:///etc/hosts").is_err());

    // 3. DestructiveConfirmModal stale context guard aborts execution.
    let spec = DestructiveConfirmSpec {
        title: "Delete tag".into(),
        action_label: "Delete".into(),
        host: "gitlab.example.com".into(),
        project: "acme/app".into(),
        target: "v1.0.0".into(),
        detail: None,
        tier: DestructiveConfirmTier::TypedName { expected: "v1.0.0".into() },
    };
    assert_eq!(evaluate_guarded_confirm(&spec, "v1.0.0", &|| false), ConfirmOutcome::AbortedStaleContext);
    assert_eq!(evaluate_guarded_confirm(&spec, "wrong", &|| true), ConfirmOutcome::RejectedMismatch);
    assert_eq!(evaluate_guarded_confirm(&spec, "v1.0.0", &|| true), ConfirmOutcome::Confirmed);

    // 4. Secret obfuscation redacts Debug (low-entropy fixture safe for gitleaks).
    let mut secret = ObfuscatedSecretState::new("aaaaaaaaaaaa");
    secret.toggle();
    let dbg = format!("{secret:?}");
    assert!(dbg.contains("[REDACTED]") && !dbg.contains("aaaaaaaaaaaa"));
    secret.on_host_changed();
    assert!(!secret.is_revealed());

    // 5. Pajamas Web defaults for unset keys + preserved explicit user overrides.
    let defaults = Prefs::default();
    assert_eq!(defaults.theme_preference(), ThemePreference::Dark);
    assert_eq!(defaults.spinner_style(), SpinnerStyle::Pajamas);
    assert_eq!(defaults.motion_mode(), MotionMode::System);
    assert_eq!(defaults.ui_font_size(), 14);
    assert_eq!(defaults.ui_font_family(), "GitLab Sans");
    assert_eq!(defaults.mono_font_family(), "GitLab Mono");
    assert_eq!(defaults.radius(), 8);

    let overridden = Prefs {
        ui_font_size: Some(16),
        spinner_style: Some("arc".into()),
        ui_font_family: Some(".SystemUIFont".into()),
        mono_font_family: Some("JetBrains Mono".into()),
        ..Prefs::default()
    };
    assert_eq!(overridden.ui_font_size(), 16);
    assert_eq!(overridden.spinner_style(), SpinnerStyle::Arc);
    assert_eq!(overridden.ui_font_family(), ".SystemUIFont");
    assert_eq!(overridden.mono_font_family(), "JetBrains Mono");

    // 6. UI-free REST v4 filter builder encodes both = and != tokens.
    let filters = MrFilterParams::from_filter_pairs([("author", false, "@ada"), ("label", true, "wip")]);
    let path = build_issues_page_path(7, &IssueListQuery { filters, ..Default::default() });
    assert!(path.contains("author_username=ada") && path.contains("not[labels]=wip"));
}

#[test]
fn zero_phantom_static_token_keys_across_gpui_app_sources() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("read_dir").flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
    }
    let color_fns = [
        "token_color(", "pajamas_color(", "token_rgba(", "require_token_color(",
        "require_token_rgba(", "tk(", "tok(",
    ];
    let mut files = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/gpui_app"), &mut files);
    let mut issues = Vec::new();
    for file in files {
        let txt = std::fs::read_to_string(&file).expect("read rs");
        let code: String = txt
            .lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n");
        for (pat, must_be_color) in
            color_fns.iter().map(|p| (*p, true)).chain([("lookup_token(", false)])
        {
            let mut rest = code.as_str();
            while let Some(pos) = rest.find(pat) {
                let prev = pos.checked_sub(1).and_then(|i| rest.as_bytes().get(i)).copied();
                let word_boundary = prev.is_none_or(|b| !b.is_ascii_alphanumeric() && b != b'_');
                let after = rest[pos + pat.len()..].trim_start();
                if word_boundary
                    && let Some(lit) = after.strip_prefix('"')
                    && let Some(end) = lit.find('"')
                {
                    let key = &lit[..end];
                    let valid = if must_be_color {
                        token_rgba(key, false).is_some() && token_rgba(key, true).is_some()
                    } else {
                        lookup_token(key).is_some()
                    };
                    if !valid {
                        issues.push(format!("{}: {pat}{key:?})", file.display()));
                    }
                }
                rest = &rest[pos + pat.len()..];
            }
        }
    }
    assert!(issues.is_empty(), "invalid/phantom Pajamas token lookups found: {issues:?}");
}
