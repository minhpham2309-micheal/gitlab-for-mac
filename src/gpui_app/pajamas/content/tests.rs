//! Unit tests for Pajamas Content Standards (datetime & text rules).

use super::*;

#[test]
fn datetime_relative_absolute_tooltip_iso_and_duration_rules() {
    // 2026-12-03T16:23:00Z = 1796314980
    let ts = 1_796_314_980_i64;
    let dt = unix_secs_to_utc(ts);
    assert_eq!((dt.year, dt.month, dt.day, dt.hour, dt.minute, dt.second), (2026, 12, 3, 16, 23, 0));
    assert_eq!(format_absolute_date(ts), "Dec 3, 2026");
    assert_eq!(format_absolute_datetime(ts), "Dec 3, 2026, 4:23pm");
    assert_eq!(format_tooltip_utc(ts), "Dec 3, 2026 4:23pm UTC");
    assert_eq!(format_iso8601_utc(ts), "2026-12-03T16:23:00Z");

    assert_eq!(format_relative(ts, ts + 20), "Just now");
    assert_eq!(format_relative(ts, ts + 300), "5 minutes ago");
    assert_eq!(format_relative(ts, ts + 7_200), "2 hours ago");
    assert_eq!(format_relative(ts, ts + 86_400), "yesterday");
    assert_eq!(format_relative(ts, ts + 3 * 86_400), "3 days ago");
    assert_eq!(format_relative(ts + 300, ts), "in 5 minutes");

    assert_eq!(format_smart_timestamp(ts, ts + 2 * 86_400, 7), "2 days ago");
    assert_eq!(format_smart_timestamp(ts, ts + 10 * 86_400, 7), "Dec 3, 2026");

    assert_eq!(format_duration(42), "00:42");
    assert_eq!(format_duration(754), "12m 34s");
    assert_eq!(format_duration(3_852), "1h 04m 12s");
}

#[test]
fn text_rules_sentence_case_pluralize_oxford_punctuation_and_counts() {
    assert_eq!(to_sentence_case("Create Merge Request for CI"), "Create merge request for CI");
    assert_eq!(pluralize(1, "job", "jobs"), "1 job");
    assert_eq!(pluralize(3, "job", "jobs"), "3 jobs");
    assert_eq!(oxford_list(&[]), "");
    assert_eq!(oxford_list(&["Alice"]), "Alice");
    assert_eq!(oxford_list(&["Alice", "Bob"]), "Alice and Bob");
    assert_eq!(oxford_list(&["Alice", "Bob", "Carol"]), "Alice, Bob, and Carol");
    assert_eq!(format_count_short(999), "999");
    assert_eq!(format_count_short(1_240), "1.2k");
    assert_eq!(format_count_short(3_420_000), "3.4m");
    assert_eq!(strip_trailing_period("Save changes."), "Save changes");
    assert_eq!(strip_trailing_period("First. Second."), "First. Second.");
    assert_eq!(ensure_sentence_punctuation("Saved changes"), "Saved changes.");
    assert_eq!(verb_action_label("Create", "Merge Request."), "Create merge request");
}
