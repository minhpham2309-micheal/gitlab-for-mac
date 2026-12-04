//! Unit tests for Pajamas Objects (`GlJobStatus`, `GlMrState`).

use super::*;

#[test]
fn job_and_merge_request_status_mappings_are_consistent() {
    assert_eq!(GlJobStatus::Success.label(), "Passed");
    assert_eq!(GlJobStatus::Failed.badge_variant(), GlBadgeVariant::Danger);
    assert_eq!(GlJobStatus::Running.icon_name(), "status_running");
    assert_eq!(GlMrState::Open.label(), "Open");
    assert_eq!(GlMrState::Merged.badge_variant(), GlBadgeVariant::Info);
    assert_eq!(GlMrState::Closed.icon_name(), "merge-request-close");
    assert_eq!(GlMrState::Locked.badge_variant(), GlBadgeVariant::Neutral);
}
