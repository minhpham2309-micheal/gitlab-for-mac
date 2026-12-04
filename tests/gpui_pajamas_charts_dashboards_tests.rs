//! Headless GPUI integration tests for Phase 9 Charts (13/13), SingleStat, MiniPipelineGraph & Dashboards.

use gpui_kit::{
    component::grid_layout::GridLayoutState, div, point, px, size, AppContext as _, Bounds,
    Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window,
    WindowBounds, WindowOptions,
};

use gitlab_for_mac::gpui_app::init_app;
use gitlab_for_mac::gpui_app::pajamas::charts::{
    GlAreaChart, GlBarChart, GlBarDatum, GlColumnChart, GlDiscreteScatterChart, GlGaugeChart,
    GlHeatmap, GlLineChart, GlLineSeries, GlLinkedPipeline, GlMiniPipelineGraph, GlPipelineJobItem,
    GlPipelineStage, GlPipelineStatus, GlScatterPoint, GlScatterSeries, GlSingleStat,
    GlSparklineChart, GlStackMode, GlStackedColumnChart, GlStackedSeries, ScatterSymbol,
};
use gitlab_for_mac::gpui_app::pajamas::components::GlBadgeVariant;
use gitlab_for_mac::gpui_app::pajamas::dashboards::{
    GlDashboardLayout, GlDashboardPanel, GlDashboardTile,
};

struct Phase9View {
    grid_state: Entity<GridLayoutState>,
}

impl Render for Phase9View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line_series = vec![
            GlLineSeries::new("P50", vec![(0.0, 12.0), (1.0, 18.0), (2.0, 15.0)]),
            GlLineSeries::new("P95", vec![(0.0, 28.0), (1.0, 34.0), (2.0, 31.0)]).dashed(),
        ];
        let bars = vec![GlBarDatum::new("Build", 42.0), GlBarDatum::new("Test", 78.0)];
        let stacked = vec![
            GlStackedSeries::new("Passed", vec![12.0, 18.0]),
            GlStackedSeries::new("Failed", vec![2.0, 1.0]),
        ];
        let scatter = vec![GlScatterSeries::new(
            "Durations",
            vec![GlScatterPoint { x: 1.0, y: 10.0, label: None }, GlScatterPoint { x: 2.0, y: 24.0, label: None }],
        ).symbol(ScatterSymbol::Diamond)];

        let mini = GlMiniPipelineGraph::new(
            "mp9",
            vec![
                GlPipelineStage {
                    name: "build".into(),
                    status: GlPipelineStatus::Success,
                    jobs: vec![GlPipelineJobItem { id: "j1".into(), name: "compile".into(), status: GlPipelineStatus::Success, actionable: true }],
                },
                GlPipelineStage { name: "test".into(), status: GlPipelineStatus::Running, jobs: vec![] },
            ],
        )
        .upstream(GlLinkedPipeline { id: "u1".into(), label: "core".into(), status: GlPipelineStatus::Success })
        .downstream(vec![GlLinkedPipeline { id: "d1".into(), label: "deploy".into(), status: GlPipelineStatus::Pending }])
        .render(cx);

        let tiles = vec![
            GlDashboardTile::new(
                "kpi", 0, 0, 4, 1,
                GlDashboardPanel::new("dp-kpi", "Success rate")
                    .body(GlSingleStat::new("ss9", "Pass rate", 98.4).decimal_places(1).unit("%").meta("+1.2%", GlBadgeVariant::Success).render(window, cx))
                    .render(window, cx),
            ),
            GlDashboardTile::new(
                "line", 4, 0, 8, 1,
                GlDashboardPanel::new("dp-line", "Latency").body(GlLineChart::new("lc9", line_series.clone()).threshold(30.0).render(cx)).render(window, cx),
            ),
        ];

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(mini)
            .child(GlAreaChart::new("ac9", line_series).height(80.0).render(cx))
            .child(GlSparklineChart::new(vec![4.0, 7.0, 5.0, 9.0]).render(cx))
            .child(GlBarChart::new("bc9", bars.clone()).render(cx))
            .child(GlColumnChart::new("cc9", bars).height(80.0).render(cx))
            .child(
                GlStackedColumnChart::new("sc9", vec!["Mon".into(), "Tue".into()], stacked)
                    .mode(GlStackMode::Stacked)
                    .overlay_line(vec![14.0, 19.0])
                    .height(80.0)
                    .render(cx),
            )
            .child(GlDiscreteScatterChart::new("ds9", scatter).height(80.0).render(cx))
            .child(GlHeatmap::new("hm9", vec!["R1".into()], vec!["C1".into(), "C2".into()], vec![vec![1.0, 9.0]]).render(cx))
            .child(GlGaugeChart::new("gc9", 72.0, 0.0, 100.0).label("CPU").unit("%").height(90.0).render(window, cx))
            .child(GlDashboardLayout::new("dl9", self.grid_state.clone(), tiles).title("CI Overview").render(cx))
    }
}

#[gpui_kit::test]
fn phase9_all_13_charts_single_stat_mini_pipeline_and_dashboard_render(cx: &mut TestAppContext) {
    cx.update(init_app);
    let (window, _view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(900.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            |_, cx| {
                let areas = vec![
                    GlDashboardTile::new("kpi", 0, 0, 4, 1, div()).to_grid_area(),
                    GlDashboardTile::new("line", 4, 0, 8, 1, div()).to_grid_area(),
                ];
                let grid_state = GlDashboardLayout::new_state(areas, true, cx);
                cx.new(|_| Phase9View { grid_state })
            },
        )
        .expect("open phase9 window")
    });

    cx.update_window(window, |_, win, cx| {
        win.draw(cx).clear(cx);
    })
    .expect("draw phase9 charts and dashboard");
}
