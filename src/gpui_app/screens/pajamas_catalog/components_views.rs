//! Core & Messaging components stories (Phases 3–4 & Utilities + Socks April Fools card).

use gpui_kit::{
    div, px, AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::*;
use crate::gpui_app::pajamas::directives::safe_html_view;
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::PajamasTokens;
use crate::gpui_app::pajamas::utilities::{
    GlFriendlyWrap, GlIntersperse, GlSprintf, GlTruncate, GlTruncatePosition,
};

/// Core interactive & display components (Phase 3 + Utilities + Socks easter egg).
pub fn render_components_core_section(dark: bool, toggle_on: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let t = PajamasTokens::for_mode(dark);

    let buttons = div().flex().flex_wrap().items_center().gap(px(SpacingScale::S2))
        .child(GlButton::new("cb-1").label("Confirm").variant(GlButtonVariant::Confirm).render(cx))
        .child(GlButton::new("cb-2").label("Secondary").category(GlButtonCategory::Secondary).render(cx))
        .child(GlButton::new("cb-3").label("Tertiary").category(GlButtonCategory::Tertiary).render(cx))
        .child(GlButton::new("cb-4").label("Danger").variant(GlButtonVariant::Danger).render(cx))
        .child(GlButton::new("cb-5").label("Loading").loading(true).render(cx))
        .child(GlButton::new("cb-6").label("Disabled").disabled(true).render(cx));

    let badges = div().flex().flex_wrap().items_center().gap(px(SpacingScale::S2))
        .child(GlBadge::new("bd-1").label("Neutral").variant(GlBadgeVariant::Neutral).render(cx))
        .child(GlBadge::new("bd-2").label("Info").variant(GlBadgeVariant::Info).render(cx))
        .child(GlBadge::new("bd-3").label("Success").variant(GlBadgeVariant::Success).render(cx))
        .child(GlBadge::new("bd-4").label("Warning").variant(GlBadgeVariant::Warning).render(cx))
        .child(GlBadge::new("bd-5").label("Danger").variant(GlBadgeVariant::Danger).render(cx))
        .child(GlBadge::new("bd-6").label("Tier").variant(GlBadgeVariant::Tier).render(cx))
        .child(GlExperimentBadge::new("bd-7", GlExperimentStage::Beta).render(cx))
        .child(GlLabel::new("lb-1", "priority::1", "#428BCA").render(cx))
        .child(GlLabel::new("lb-2", "pajamas", "#108548").render(cx));

    let avatars = div().flex().items_center().gap(px(SpacingScale::S3))
        .child(GlAvatar::new("Ada Lovelace").size(GlAvatarSize::Px32).render(None, cx))
        .child(GlAvatarsInline::new(vec![GlAvatar::new("Ada"), GlAvatar::new("Grace"), GlAvatar::new("Linus"), GlAvatar::new("Ken")]).max_visible(3).render(None, cx))
        .child(GlToken::new("tk-1", "author:@ada").render(cx))
        .child(GlLink::new("lk-1", "Pajamas docs").href("https://design.gitlab.example.com").render(cx));

    let controls = div().flex().items_center().gap(px(SpacingScale::S4))
        .child(GlSegmentedControl::new("seg-1", vec![GlSegmentedOption::new("all", "All"), GlSegmentedOption::new("open", "Open"), GlSegmentedOption::new("merged", "Merged")], "open").render(cx))
        .child(GlToggle::new("tgl-1", "Live polling", toggle_on).label_position(GlToggleLabelPosition::Left).render(window, cx));

    let utils = div().flex().flex_col().gap(px(SpacingScale::S2)).p(px(SpacingScale::S3))
        .rounded(BorderRadius::Md.px()).border_1().border_color(t.border_subtle.hsla())
        .child(GlTruncate::new("cat-tr", "src/gpui_app/pajamas/foundations/typography.rs", 28).position(GlTruncatePosition::Middle).render(cx))
        .child(GlFriendlyWrap::new("group/subgroup/gitlab-for-mac").render())
        .child(GlIntersperse::new(vec![div().child("Build").into_any_element(), div().child("Test").into_any_element(), div().child("Deploy").into_any_element()]).render())
        .child(GlSprintf::new("Merged %{count} commits into %{branch}")
            .slot("count", div().font_weight(FontWeightToken::Semibold.weight()).child("4"))
            .slot("branch", div().font_weight(FontWeightToken::Semibold.weight()).child("main")).render())
        .child(safe_html_view("cat-sh", "<strong>Sanitized HTML</strong> <script>blocked()</script>"));

    // Official `design.gitlab.com/components/socks` April Fools easter egg card!
    let socks_card = div().p(px(SpacingScale::S4)).rounded(BorderRadius::Lg.px())
        .border_1().border_color(t.border_default.hsla()).bg(t.status_brand_bg.hsla())
        .flex().items_center().gap(px(SpacingScale::S3))
        .child(GlIcon::new("tanuki").size(GlIconSize::Px24).color(t.status_brand_icon.hsla()).build(cx))
        .child(div().flex().flex_col().gap(px(2.0))
            .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.status_brand_text.hsla()).child("GlSocks (Pajamas April Fools Easter Egg)"))
            .child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child("Cozy Tanuki-orange crew socks — 100% cotton, zero runtime allocations, WCAG AA cozy.")));

    div().flex().flex_col().gap(px(SpacingScale::S4))
        .child(buttons).child(badges).child(avatars).child(controls).child(utils).child(socks_card)
        .into_any_element()
}

/// Messaging, Feedback & Containers stories (Phase 4).
pub fn render_components_messaging_section(reduce_override: Option<bool>, window: &mut Window, cx: &mut App) -> AnyElement {
    div().flex().flex_col().gap(px(SpacingScale::S4))
        .child(GlBroadcastMessage::new("cat-bc", "Scheduled maintenance window at 02:00 UTC.").theme(GlBroadcastTheme::Indigo).render(cx))
        .child(GlAlert::new("cat-al-i", "Offline catalog uses synthetic fixtures with zero network calls.").title("Info alert").variant(GlAlertVariant::Info).render(window, cx))
        .child(GlAlert::new("cat-al-s", "All 1,120 Pajamas tokens compiled cleanly.").variant(GlAlertVariant::Success).dismissible(false).render(window, cx))
        .child(GlBanner::new("cat-bn", "Explore GitLab Pajamas", "Native GPUI tokens, animations, and charts.", "Inspect tokens").render(cx))
        .child(GlCard::new().id("cat-card").header(div().child("GlCard Header")).child(div().child("Card body content with Pajamas borders.")).render(cx))
        .child(GlAttributeList::new(vec![
            GlAttributeItem::new("Branch", "main").icon("branch"),
            GlAttributeItem::new("Updated", "5 minutes ago").icon("clock"),
        ]).render(cx))
        .child(GlAccordion::new(vec![
            GlAccordionItem::new("cat-a1", "What is Pajamas?", true, div().child("GitLab's design system.")).reduce_motion_override(reduce_override),
            GlAccordionItem::new("cat-a2", "Does this run offline?", false, div().child("Yes — 100% bundled.")).reduce_motion_override(reduce_override),
        ]).render(window, cx))
        .child(GlEmptyState::new("cat-es", "No open merge requests").description("Create a branch and push to open your first merge request.").illustration("empty-state/empty-merge-requests-md").mode(GlEmptyStateMode::Compact).render(cx))
        .child(GlMarkdown::new("cat-md", "**Pajamas Markdown** supports `inline code` and safe sanitized links.").offline_only(true).render(cx))
        .into_any_element()
}
