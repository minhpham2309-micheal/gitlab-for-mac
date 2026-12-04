//! Data Visualization Charts, Dashboards, Patterns, Duo UI Kit, Objects, Content & A11y catalog stories.

use gpui_kit::{
    component::grid_layout::GridLayoutState,
    div, px, AnyElement, App, Entity, IntoElement as _, ParentElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::a11y::audit_pajamas_tokens;
use crate::gpui_app::pajamas::charts::*;
use crate::gpui_app::pajamas::components::{GlBadge, GlBadgeVariant};
use crate::gpui_app::pajamas::content::{
    format_absolute_datetime, format_duration, format_relative, oxford_list, pluralize,
};
use crate::gpui_app::pajamas::dashboards::{GlDashboardLayout, GlDashboardPanel, GlDashboardTile};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::objects::*;
use crate::gpui_app::pajamas::patterns::*;
use crate::gpui_app::pajamas::tokens::PajamasTokens;

/// Data Visualization (all 13 chart primitives), Mini Pipeline Graph & Dashboard Grid stories.
pub fn render_charts_and_dashboards_section(
    grid_state: &Entity<GridLayoutState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let line = GlLineChart::new("cat-ln", vec![
        GlLineSeries::new("Pipelines", vec![(0.0, 14.0), (1.0, 22.0), (2.0, 19.0), (3.0, 31.0)]),
        GlLineSeries::new("Target", vec![(0.0, 20.0), (3.0, 20.0)]).dashed(),
    ]).title("Pipeline Throughput").height(140.0).render(cx);

    let area = GlAreaChart::new("cat-ar", vec![
        GlLineSeries::new("Success %", vec![(0.0, 88.0), (1.0, 92.0), (2.0, 95.0), (3.0, 98.0)]),
    ]).title("CI Pass Rate").height(130.0).threshold(90.0).render(cx);

    let bar = GlBarChart::new("cat-br", vec![GlBarDatum::new("build", 32.0), GlBarDatum::new("test", 64.0), GlBarDatum::new("deploy", 18.0)]).title("Stage Duration (s)").render(cx);
    let col = GlColumnChart::new("cat-cl", vec![GlBarDatum::new("Mon", 12.0), GlBarDatum::new("Tue", 19.0), GlBarDatum::new("Wed", 15.0)]).title("Merged MRs").height(120.0).render(cx);
    let stacked = GlStackedColumnChart::new("cat-st", vec!["W1".into(), "W2".into()], vec![
        GlStackedSeries::new("Passed", vec![18.0, 24.0]),
        GlStackedSeries::new("Failed", vec![3.0, 2.0]),
    ]).title("Weekly Builds").height(130.0).render(cx);
    let scatter = GlDiscreteScatterChart::new("cat-sc", vec![
        GlScatterSeries::new("Runners", vec![
            GlScatterPoint { x: 1.0, y: 12.0, label: None },
            GlScatterPoint { x: 2.0, y: 28.0, label: None },
            GlScatterPoint { x: 3.0, y: 19.0, label: None },
        ]).symbol(ScatterSymbol::Diamond),
    ]).title("Job Latency").height(120.0).render(cx);
    let heat = GlHeatmap::new("cat-hm", vec!["AM".into(), "PM".into()], vec!["M".into(), "T".into(), "W".into()], vec![vec![2.0, 7.0, 5.0], vec![9.0, 4.0, 8.0]]).title("Merge Activity").render(cx);
    let gauge = GlGaugeChart::new("cat-gg", 84.0, 0.0, 100.0).label("Coverage").unit("%").render(window, cx);
    let stat = GlSingleStat::new("cat-ss", "Deployment Frequency", 42.0).unit("/wk").meta("+14%", GlBadgeVariant::Success).render(window, cx);
    let spark = GlSparklineChart::new(vec![4.0, 7.0, 5.0, 11.0, 9.0, 14.0]).render(cx);

    let mini_pipe = GlMiniPipelineGraph::new("cat-mp", vec![
        GlPipelineStage { name: "build".into(), status: GlPipelineStatus::Success, jobs: vec![GlPipelineJobItem { id: "1".into(), name: "compile".into(), status: GlPipelineStatus::Success, actionable: false }] },
        GlPipelineStage { name: "verify".into(), status: GlPipelineStatus::Running, jobs: vec![GlPipelineJobItem { id: "2".into(), name: "clippy".into(), status: GlPipelineStatus::Running, actionable: true }] },
        GlPipelineStage { name: "deploy".into(), status: GlPipelineStatus::Manual, jobs: vec![GlPipelineJobItem { id: "3".into(), name: "release".into(), status: GlPipelineStatus::Manual, actionable: true }] },
    ]).render(cx);

    let tiles = vec![
        GlDashboardTile::new("dp-1", 0, 0, 6, 1, GlDashboardPanel::new("dp-p1", "KPI Summary").body(stat).render(window, cx)),
        GlDashboardTile::new("dp-2", 6, 0, 6, 1, GlDashboardPanel::new("dp-p2", "Velocity Trend").body(spark).render(window, cx)),
    ];

    div().flex().flex_col().gap(px(SpacingScale::S4))
        .child(mini_pipe)
        .child(GlDashboardLayout::new("cat-dl", grid_state.clone(), tiles).render(cx))
        .child(div().flex().gap(px(SpacingScale::S3)).child(div().flex_1().child(line)).child(div().flex_1().child(area)))
        .child(div().flex().gap(px(SpacingScale::S3)).child(div().flex_1().child(bar)).child(div().flex_1().child(col)))
        .child(div().flex().gap(px(SpacingScale::S3)).child(div().flex_1().child(stacked)).child(div().flex_1().child(scatter)))
        .child(div().flex().gap(px(SpacingScale::S3)).child(div().flex_1().child(heat)).child(gauge))
        .into_any_element()
}

/// Product Patterns & GitLab Duo UI Kit offline stories (Phase 10).
pub fn render_patterns_and_duo_section(
    secret_state: &ObfuscatedSecretState,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let graph = GlGraphCanvas::new("cat-gc", vec![
        GraphNode { id: "a".into(), title: "Build".into(), subtitle: Some("42s".into()), x: 20.0, y: 32.0, width: 130.0, height: 64.0, badge: Some(("passed".into(), GlBadgeVariant::Success)) },
        GraphNode { id: "b".into(), title: "Test".into(), subtitle: Some("1m 12s".into()), x: 210.0, y: 18.0, width: 130.0, height: 64.0, badge: Some(("passed".into(), GlBadgeVariant::Success)) },
        GraphNode { id: "c".into(), title: "Package".into(), subtitle: Some("28s".into()), x: 210.0, y: 102.0, width: 130.0, height: 64.0, badge: Some(("manual".into(), GlBadgeVariant::Neutral)) },
    ], vec![
        GraphEdge { from: "a".into(), to: "b".into(), highlighted: true },
        GraphEdge { from: "a".into(), to: "c".into(), highlighted: false },
    ]).height(200.0).render(cx);

    let mr_rep = MrReportWidget::new("cat-mrw", "Code quality", "No new degradations found")
        .status(MrReportStatus::Success).expanded(true)
        .findings(vec![MrReportFinding { severity: GlBadgeVariant::Info, severity_label: "Info".into(), title: "0 clippy warnings".into(), location: Some("src/gpui_app".into()), href: None }])
        .render(window, cx);

    let duo_chat = DuoChatPanel::new("cat-duo", vec![
        DuoChatMessage { role: DuoMessageRole::User, text: "/explain PajamasTokens".into(), code_snippet: None },
        DuoChatMessage { role: DuoMessageRole::Assistant, text: "Compiled at build time from DTCG tokens.".into(), code_snippet: Some("let t = cx.pajamas();".into()) },
    ]).draft("/ex").render(cx);

    let duo_flow = DuoFlowCard::new("cat-df", "Automate release notes", vec![
        DuoFlowStep { title: "Read merged PR titles".into(), detail: Some("12 commits analyzed".into()), status: DuoFlowStepStatus::Approved },
        DuoFlowStep { title: "Draft CHANGELOG entry".into(), detail: None, status: DuoFlowStepStatus::Pending },
    ]).awaiting_approval(true).render(cx);

    div().flex().flex_col().gap(px(SpacingScale::S4))
        .child(DuoAiDisclaimerBanner::new("cat-daib", "Offline Duo UI Kit showcase — zero network requests.").render(cx))
        .child(div().flex().items_center().gap(px(SpacingScale::S3))
            .child(DuoCtaButton::new("cat-dcta", "Ask GitLab Duo").render(cx))
            .child(SaveFeedbackBar::new("cat-sfb", SaveFeedbackState::Saved("Saved offline".into())).render(window, cx)))
        .child(ObfuscatedSecretField::new("cat-sec", "Synthetic Token Demo", secret_state.clone()).render(cx))
        .child(DragDropList::new("cat-ddl", vec!["Stage 1: Build".into(), "Stage 2: Verify".into(), "Stage 3: Release".into()]).render(cx))
        .child(mr_rep).child(graph).child(duo_chat).child(duo_flow)
        .into_any_element()
}

/// Objects, Content Standards & Live WCAG 2.1 Contrast Audit stories (Phase 11).
pub fn render_objects_content_a11y_section(dark: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let t = PajamasTokens::for_mode(dark);
    let ts = 1_796_314_980_i64;
    let job = GlJobSpec {
        id: 8812, name: "cargo-test".into(), stage: "verify".into(), status: GlJobStatus::Success,
        duration_secs: Some(754), coverage_pct: Some(94.2), failure_reason: None,
        can_retry: true, can_cancel: false, can_play: false, has_artifacts: true,
    };
    let mr = GlMrSpec {
        iid: 38, title: "Pajamas Design System Catalog".into(), draft: false, state: GlMrState::Open,
        source_branch: "feat/pajamas-milestone-2".into(), target_branch: "main".into(),
        approvals: 2, approvals_required: 2, reviewers: vec!["Ada".into(), "Grace".into()],
        pipeline_stages: vec![GlPipelineStage { name: "verify".into(), status: GlPipelineStatus::Success, jobs: vec![] }],
        has_conflicts: false, pipeline_creating: false, updated_label: format_relative(ts, ts + 300).into(),
    };

    let mut audit = div().flex().flex_col().gap(px(4.0))
        .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla())
            .child(format!("WCAG 2.1 Contrast Audit ({} mode)", if dark { "Dark" } else { "Light" })));
    for (ix, row) in audit_pajamas_tokens(dark).into_iter().enumerate() {
        audit = audit.child(
            div().px(px(SpacingScale::S3)).py(px(4.0)).rounded(BorderRadius::Sm.px())
                .border_1().border_color(t.border_subtle.hsla()).flex().items_center().justify_between()
                .child(div().text_size(TypeScale::S100.px()).text_color(t.text_default.hsla()).child(row.name))
                .child(GlBadge::new(format!("wcag-{ix}")).label(format!("{:.2}:1 AA", row.ratio))
                    .variant(if row.passed { GlBadgeVariant::Success } else { GlBadgeVariant::Danger }).render(cx)),
        );
    }

    let content_card = div().p(px(SpacingScale::S3)).rounded(BorderRadius::Md.px())
        .border_1().border_color(t.border_subtle.hsla()).flex().flex_col().gap(px(4.0)).text_size(TypeScale::S200.px())
        .child(format!("Relative: {} · Absolute: {}", format_relative(ts, ts + 7_200), format_absolute_datetime(ts)))
        .child(format!("Duration: {} · Plural: {} · Oxford: {}", format_duration(754), pluralize(3, "job", "jobs"), oxford_list(&["Tokens", "Motion", "A11y"])));

    div().flex().flex_col().gap(px(SpacingScale::S4))
        .child(GlObjectHeader::new("cat-oh", "Merge Request", "!38", "Pajamas Design System", "Open", GlBadgeVariant::Success).render(cx))
        .child(GlJobRow::new("cat-jr", job).render(cx))
        .child(GlMergeRequestCard::new("cat-mr", mr).render(window, cx))
        .child(content_card)
        .child(audit)
        .into_any_element()
}
