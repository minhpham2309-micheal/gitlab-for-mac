//! Unit tests for Pajamas utilities (`GlFriendlyWrap`, `GlSprintf`, `GlTruncate`, `GlIntersectionObserver`).

use gpui_kit::{point, px, size, Bounds};

use super::{
    friendly_wrap_text, is_bounds_intersecting, parse_sprintf_segments, truncate_text,
    GlTruncatePosition, SprintfSegment,
};

#[test]
fn friendly_wrap_inserts_zero_width_break_points() {
    let wrapped = friendly_wrap_text("group/sub_dir-name.rs");
    assert!(wrapped.contains("/\u{200B}"));
    assert!(wrapped.contains("_\u{200B}"));
    assert!(wrapped.contains("-\u{200B}"));
    assert!(wrapped.contains(".\u{200B}"));
}

#[test]
fn sprintf_parses_named_slots_and_preserves_literals() {
    let segs = parse_sprintf_segments("Merged by %{author} into %{branch}!");
    assert_eq!(
        segs,
        vec![
            SprintfSegment::Literal("Merged by ".into()),
            SprintfSegment::Slot("author".into()),
            SprintfSegment::Literal(" into ".into()),
            SprintfSegment::Slot("branch".into()),
            SprintfSegment::Literal("!".into()),
        ]
    );
}

#[test]
fn truncate_is_unicode_safe_across_start_middle_and_end() {
    let emoji = "🚀gitlab-pajamas-🎉-design";
    let (end_t, was_end) = truncate_text(emoji, 8, GlTruncatePosition::End);
    assert!(was_end);
    assert_eq!(end_t.chars().count(), 8);
    assert!(end_t.ends_with('\u{2026}'));

    let (start_t, was_start) = truncate_text(emoji, 8, GlTruncatePosition::Start);
    assert!(was_start);
    assert!(start_t.starts_with('\u{2026}'));

    let (mid_t, was_mid) = truncate_text(emoji, 9, GlTruncatePosition::Middle);
    assert!(was_mid);
    assert!(mid_t.contains('\u{2026}'));
    assert_eq!(mid_t.chars().count(), 9);

    let (same, untouched) = truncate_text("short", 10, GlTruncatePosition::End);
    assert!(!untouched);
    assert_eq!(same, "short");
}

#[test]
fn intersection_observer_bounds_math_detects_viewport_overlap() {
    let vp = Bounds::new(point(px(0.0), px(0.0)), size(px(800.0), px(600.0)));
    let inside = Bounds::new(point(px(10.0), px(500.0)), size(px(100.0), px(40.0)));
    let below = Bounds::new(point(px(10.0), px(700.0)), size(px(100.0), px(40.0)));
    assert!(is_bounds_intersecting(vp, inside, 0.0));
    assert!(!is_bounds_intersecting(vp, below, 0.0));
    assert!(is_bounds_intersecting(vp, below, 120.0));
}
