//! Pajamas Product Patterns (29/29) & GitLab Duo Agent Platform UI Kit (Phase 10).

pub mod duo_agents;
pub mod duo_chat;
pub mod graph_canvas;
pub mod interaction;
pub mod lists_disclosure;
pub mod messaging_feedback;
pub mod mr_reports;
pub mod navigation_forms;

#[cfg(test)]
mod tests;

pub use self::duo_agents::{DuoAiDisclaimerBanner, DuoFlowCard, DuoFlowStep, DuoFlowStepStatus};
pub use self::duo_chat::{
    filter_slash_commands, DuoChatMessage, DuoChatPanel, DuoCtaButton, DuoFeedbackBar,
    DuoFeedbackVote, DuoMessageRole, DuoSlashCommand, DuoSlashCommandMenu, DUO_SLASH_COMMANDS,
};
pub use self::graph_canvas::{
    cubic_bezier_points, GlGraphCanvas, GraphEdge, GraphNode, GraphViewport,
};
pub use self::interaction::{
    handle_keyboard_reorder, reorder_item, AffordanceStyle, DragDropList, FeatureHotspot,
    FeatureStage, FeatureStageBadge, KeyboardShortcutsModal, ObfuscatedSecretField,
    ObfuscatedSecretState, ShortcutGroup,
};
pub use self::lists_disclosure::{
    ContextualHelp, EmbeddedCrudCard, EmptyStatePreset, ProgressiveDisclosure, SettingsSection,
    ShowMoreControl,
};
pub use self::messaging_feedback::{
    evaluate_guarded_confirm, recommend_messaging_pattern, ConfirmContextGuard, ConfirmOutcome,
    DestructiveConfirmModal, DestructiveConfirmSpec, DestructiveConfirmTier, LoadingOrchestrator,
    LoadingPhase, MessagingContext, MessagingPattern, SaveFeedbackBar, SaveFeedbackState,
};
pub use self::mr_reports::{MrReportFinding, MrReportStatus, MrReportWidget};
pub use self::navigation_forms::{
    DashboardPattern, FilterBarPattern, FormPageShell, NotificationRoute,
    NotificationRoutingPolicy, SearchHeaderPattern, SuperSidebarPattern,
};

/// Canonical slugs for all 29 `design.gitlab.com/patterns/` pages covered by this module.
pub const ALL_PATTERN_NAMES: &[&str] = &[
    "affordance",
    "choosing-a-messaging-pattern",
    "contextual-help-and-info",
    "dashboards",
    "destructive-actions",
    "drag-and-drop",
    "embedded-lists",
    "empty-states",
    "feature-discovery",
    "feature-management",
    "filtering",
    "forms",
    "duo-ai-human-interaction",
    "duo-agents-and-flows",
    "duo-calls-to-action",
    "duo-chat-interface",
    "duo-feedback",
    "duo-slash-commands",
    "graph-canvas",
    "keyboard-shortcuts",
    "loading",
    "merge-request-reports",
    "navigation-sidebar",
    "notifications",
    "obfuscation",
    "progressive-disclosure",
    "saving-and-feedback",
    "searching",
    "show-more",
    "settings-management",
];
