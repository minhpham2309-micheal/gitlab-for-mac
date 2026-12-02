use gpui_kit::{
    component::switch::Switch,
    div, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    TestSupportExt as _,
};

use crate::prefs::Prefs;

use super::preferences::PreferencesView;
use super::preferences_cards::{card_shell, setting_row};

pub fn render_realtime_card(
    prefs: &Prefs,
    cx: &mut Context<PreferencesView>,
) -> impl IntoElement + use<> {
    let enabled = prefs.realtime_updates();
    card_shell("Sync & Real-time", cx)
        .id("pref-realtime-card")
        .child(setting_row(
            "Real-time updates",
            "Stream live pipeline and merge request updates over WebSocket with automatic polling fallback",
            div()
                .id("pref-realtime-controls")
                .flex()
                .items_center()
                .child(
                    Switch::new("pref-realtime-toggle")
                        .checked(enabled)
                        .accessibility_label("Real-time updates")
                        .on_change(cx.listener(|v, &next, _, cx| {
                            v.apply(move |p| p.realtime_updates = Some(next), cx);
                        })),
                )
                .test_support(),
            cx,
        ))
        .test_support()
}
