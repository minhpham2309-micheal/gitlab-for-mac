//! Unit tests for Phase 8 `SafeHtml` HTML5 mXSS / entity / SSRF defenses & `SafeLinkExt`.

use super::{sanitize_rich_html, SafeHtml, SafeLinkExt};

#[test]
fn safe_html_defeats_mxss_nested_tags_entity_protocols_and_ssrf_images() {
    // 1. Nested script smuggling & event handlers.
    let nested = sanitize_rich_html("<scr<script>ipt>alert(1)</script><p onclick=\"evil()\">ok</p>");
    assert!(!nested.to_ascii_lowercase().contains("<script"));
    assert!(!nested.to_ascii_lowercase().contains("onclick"));
    assert!(nested.contains("ok"));

    // 2. HTML entity-encoded javascript: URI.
    let ent = sanitize_rich_html("<a href=\"&#106;avascript:alert(1)\">click</a>");
    assert!(!ent.to_ascii_lowercase().contains("javascript:"));
    assert!(ent.contains("click"));

    // 3. Foreign SVG/MathML & iframe injection.
    let foreign = sanitize_rich_html(
        "<svg><onload=alert(1)></svg><iframe src=\"https://evil.example.com\"></iframe><kbd>K</kbd>",
    );
    assert!(!foreign.to_ascii_lowercase().contains("<svg"));
    assert!(!foreign.to_ascii_lowercase().contains("<iframe"));
    assert!(foreign.contains("<kbd>K</kbd>"));

    // 4. SSRF cloud metadata & private IP image targets stripped by attribute_filter.
    let ssrf = sanitize_rich_html(
        "<img src=\"http://169.254.169.254/latest/meta-data\" alt=\"meta\"><img src=\"https://cdn.example.com/ok.png\" alt=\"ok\">",
    );
    assert!(!ssrf.contains("169.254.169.254"));
    assert!(ssrf.contains("https://cdn.example.com/ok.png"));

    // 5. GitLab safe elements (<details>, <summary>, <table>, <sub>, <sup>) preserved.
    let safe = SafeHtml::sanitize("<details><summary>More</summary><table><tr><td>H<sub>2</sub>O</td></tr></table></details>");
    assert!(safe.as_str().contains("<details>"));
    assert!(safe.as_str().contains("<summary>More</summary>"));
    assert!(safe.as_str().contains("<sub>2</sub>"));
}

#[test]
fn safe_link_blocks_dangerous_schemes_using_synthetic_paths() {
    assert!(<gpui_kit::Stateful<gpui_kit::Div> as SafeLinkExt>::is_safe_href(
        "https://gitlab.example.com/group/project"
    ));
    for bad in [
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "file:///opt/synthetic/secret.txt",
        "smb://internal.test/share",
    ] {
        assert!(
            !<gpui_kit::Stateful<gpui_kit::Div> as SafeLinkExt>::is_safe_href(bad),
            "should block {bad}"
        );
    }
}
