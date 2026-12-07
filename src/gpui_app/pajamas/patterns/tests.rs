//! Unit tests for Phase 10 Pajamas Product Patterns & GitLab Duo UI Kit.

use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

use super::*;

#[test]
fn messaging_recommender_covers_all_six_pajamas_outcomes() {
    assert_eq!(recommend_messaging_pattern(MessagingContext { requires_immediate_decision: true, ..Default::default() }), MessagingPattern::Modal);
    assert_eq!(recommend_messaging_pattern(MessagingContext { system_wide_announcement: true, ..Default::default() }), MessagingPattern::BroadcastMessage);
    assert_eq!(recommend_messaging_pattern(MessagingContext { promotional_or_onboarding: true, ..Default::default() }), MessagingPattern::Banner);
    assert_eq!(recommend_messaging_pattern(MessagingContext { inline_contextual_help: true, ..Default::default() }), MessagingPattern::Popover);
    assert_eq!(recommend_messaging_pattern(MessagingContext { transient_confirmation: true, ..Default::default() }), MessagingPattern::Toast);
    assert_eq!(recommend_messaging_pattern(MessagingContext::default()), MessagingPattern::Alert);
}

#[test]
fn destructive_confirm_guard_blocks_stale_context_and_typed_mismatch() {
    let spec = DestructiveConfirmSpec {
        title: "Delete protected tag".into(),
        action_label: "Delete tag".into(),
        host: "gitlab.example.com".into(),
        project: "acme/core".into(),
        target: "v1.0.0".into(),
        detail: Some("Cannot be undone.".into()),
        tier: DestructiveConfirmTier::TypedName { expected: "v1.0.0".into() },
    };
    let fresh = Arc::new(AtomicBool::new(true));
    let guard = { let f = fresh.clone(); move || f.load(Ordering::SeqCst) };

    assert_eq!(evaluate_guarded_confirm(&spec, "wrong", &guard), ConfirmOutcome::RejectedMismatch);
    assert_eq!(evaluate_guarded_confirm(&spec, "v1.0.0", &guard), ConfirmOutcome::Confirmed);

    // Simulating host/tab/project epoch change invalidates guard immediately before execution.
    fresh.store(false, Ordering::SeqCst);
    assert_eq!(evaluate_guarded_confirm(&spec, "v1.0.0", &guard), ConfirmOutcome::AbortedStaleContext);
}

#[test]
fn obfuscated_secret_redacts_debug_and_remasks_on_blur_host_change_and_timer() {
    // Strictly low-entropy synthetic fixture safe for gitleaks --ignore-gitleaks-allow.
    let mut state = ObfuscatedSecretState::new("aaaaaaaaaaaa");
    assert!(!state.is_revealed());
    assert_eq!(state.display_value(), "••••••••••••");

    state.toggle();
    assert!(state.is_revealed());
    assert_eq!(state.display_value(), "aaaaaaaaaaaa");

    let dbg = format!("{state:?}");
    assert!(dbg.contains("[REDACTED]"));
    assert!(!dbg.contains("aaaaaaaaaaaa"));

    state.tick_elapsed(29);
    assert!(state.is_revealed());
    state.tick_elapsed(30);
    assert!(!state.is_revealed());

    state.toggle();
    state.on_window_blur();
    assert!(!state.is_revealed());

    state.toggle();
    state.on_host_changed();
    assert!(!state.is_revealed());
}

#[test]
fn drag_drop_keyboard_reorder_duo_slash_and_graph_viewport_math() {
    let mut items = vec!["a", "b", "c"];
    assert_eq!(handle_keyboard_reorder(&mut items, 1, true), Some(0));
    assert_eq!(items, vec!["b", "a", "c"]);
    assert_eq!(handle_keyboard_reorder(&mut items, 0, true), None);
    assert_eq!(handle_keyboard_reorder(&mut items, 0, false), Some(1));
    assert_eq!(items, vec!["a", "b", "c"]);

    assert!(filter_slash_commands("hello").is_empty());
    assert_eq!(filter_slash_commands("/").len(), DUO_SLASH_COMMANDS.len());
    assert_eq!(filter_slash_commands("/ex").len(), 1);
    assert_eq!(filter_slash_commands("/ex")[0].command, "/explain");

    let nodes = vec![
        GraphNode { id: "a".into(), title: "Build".into(), subtitle: None, x: 0.0, y: 0.0, width: 140.0, height: 60.0, badge: None },
        GraphNode { id: "b".into(), title: "Deploy".into(), subtitle: None, x: 260.0, y: 120.0, width: 140.0, height: 60.0, badge: None },
    ];
    let mut vp = GraphViewport::fit_to_nodes(&nodes, 600.0, 300.0, 20.0);
    assert!(vp.zoom >= GraphViewport::MIN_ZOOM && vp.zoom <= GraphViewport::MAX_ZOOM);
    let before = vp.zoom;
    vp.zoom_in();
    assert!(vp.zoom > before);
    vp.zoom_out();
    assert!((vp.zoom - before).abs() < 0.01);
    assert_eq!(cubic_bezier_points((0.0, 0.0), (50.0, 0.0), (50.0, 100.0), (100.0, 100.0), 10).len(), 11);

    assert_eq!(LoadingOrchestrator::resolve_phase(true, 100), LoadingPhase::PendingSilent);
    assert_eq!(LoadingOrchestrator::resolve_phase(true, 300), LoadingPhase::LoadingIndicator);
    assert_eq!(LoadingOrchestrator::resolve_phase(false, 500), LoadingPhase::ContentReady);
    assert!(ALL_PATTERN_NAMES.len() >= 29);
}

#[gpui_kit::test]
fn confirm_context_guard_reads_live_app_state(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::AppContext as _;
    let live = cx.update(|cx| cx.new(|_| true));
    let guard: ConfirmContextGuard = std::rc::Rc::new({
        let live = live.clone();
        move |app| *live.read(app)
    });
    let spec = DestructiveConfirmSpec {
        title: "Archive label".into(),
        action_label: "Archive".into(),
        host: "gitlab.example.com".into(),
        project: "acme/app".into(),
        target: "bug".into(),
        detail: None,
        tier: DestructiveConfirmTier::Standard,
    };
    cx.update(|cx| {
        assert_eq!(evaluate_guarded_confirm(&spec, "", &|| guard(cx)), ConfirmOutcome::Confirmed);
        live.update(cx, |v, _| *v = false);
        assert_eq!(evaluate_guarded_confirm(&spec, "", &|| guard(cx)), ConfirmOutcome::AbortedStaleContext);
    });
}
