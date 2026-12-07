//! Destructive confirmation modal bridge routed through Pajamas [`DestructiveConfirmModal`].
//!
//! Strictly preserves `Host / Project / Target` pinning, `window.open_alert_dialog`,
//! `window.has_active_dialog(cx)`, `window.close_all_dialogs(cx)`, and optional
//! `ConfirmContextGuard` epoch re-validation.

use gpui_kit::{App, Window};

use super::pajamas::patterns::{
    DestructiveConfirmModal, DestructiveConfirmSpec, DestructiveConfirmTier,
};

#[derive(Debug, Clone)]
pub struct DestructiveConfirm {
    pub title: String,
    pub action_label: String,
    pub host: String,
    pub project: String,
    pub target: String,
    pub detail: String,
}

impl DestructiveConfirm {
    pub fn into_spec(self, tier: DestructiveConfirmTier) -> DestructiveConfirmSpec {
        DestructiveConfirmSpec {
            title: self.title.into(),
            action_label: self.action_label.into(),
            host: self.host.into(),
            project: self.project.into(),
            target: self.target.into(),
            detail: (!self.detail.is_empty()).then(|| self.detail.into()),
            tier,
        }
    }
}

pub fn format_confirm_summary(req: &DestructiveConfirm) -> String {
    format!(
        "Host: {}\nProject: {}\nTarget: {}\n\n{}",
        req.host, req.project, req.target, req.detail
    )
}

/// Open a Tier-1 Pajamas destructive confirmation dialog via `window.open_alert_dialog`.
pub fn open_destructive_confirm(
    req: DestructiveConfirm,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    open_guarded_destructive_confirm(req, DestructiveConfirmTier::Standard, |_| true, on_confirm, window, cx);
}

/// Open a Tier-1 or Tier-2 Pajamas destructive confirmation dialog with explicit context-epoch guard.
pub fn open_guarded_destructive_confirm(
    req: DestructiveConfirm,
    tier: DestructiveConfirmTier,
    guard: impl Fn(&App) -> bool + 'static,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    DestructiveConfirmModal::new(req.into_spec(tier), guard, on_confirm).open(window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_summary_includes_host_project_and_target() {
        let req = DestructiveConfirm {
            title: "Merge MR".into(),
            action_label: "Merge".into(),
            host: "gitlab.example.com".into(),
            project: "team/service".into(),
            target: "!42".into(),
            detail: "This will merge !42 into main.".into(),
        };
        let summary = format_confirm_summary(&req);
        assert!(summary.contains("gitlab.example.com"));
        assert!(summary.contains("team/service"));
        assert!(summary.contains("!42"));
    }
}
