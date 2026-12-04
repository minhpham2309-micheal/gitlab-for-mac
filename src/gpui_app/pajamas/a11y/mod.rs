//! Pajamas Accessibility Compliance (10/10 guidelines: WCAG 2.1 contrast audit,
//! focus return, roving keyboard focus, skip links, and GPUI AccessKit semantics).

pub mod contrast;
pub mod focus;
pub mod semantics;

#[cfg(test)]
mod tests;

pub use self::contrast::{
    audit_pajamas_tokens, composite_over, relative_luminance, wcag_contrast_ratio,
    ContrastAuditRow, WcagLevel,
};
pub use self::focus::{FocusReturnHandle, RovingFocusGroup, RovingMove, RovingOrientation, SkipLink};
pub use self::semantics::{sr_only, PajamasA11yExt};

/// Canonical slugs for all 10 `design.gitlab.com/accessibility/` guidelines codified here.
pub const ALL_A11Y_GUIDELINES: &[&str] = &[
    "statement-of-compliance",
    "inclusive-design-principles",
    "best-practices",
    "gitlab-acr",
    "evaluating-overview",
    "evaluating-visual",
    "evaluating-content-and-semantics",
    "evaluating-keyboard-only",
    "evaluating-focus-management",
    "evaluating-screen-readers",
];
