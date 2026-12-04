//! Pajamas Data Visualization: 55 `data-viz` tokens, all 13 Chart components,
//! `GlSingleStat`, and `GlMiniPipelineGraph`.

pub mod bar_column;
pub mod chart_base;
pub mod gauge;
pub mod line_area;
pub mod mini_pipeline_graph;
pub mod palette;
pub mod scatter_heatmap;
pub mod single_stat;

#[cfg(test)]
mod tests;

pub use self::bar_column::{
    stacked_column_totals, GlBarChart, GlBarDatum, GlColumnChart, GlStackMode,
    GlStackedColumnChart, GlStackedSeries,
};
pub use self::chart_base::{
    compute_series_stats, ChartSeriesStats, GlChart, GlChartLegend, GlChartLegendItem,
    GlChartSeriesLabel, GlChartTooltip, GlChartTooltipRow, SeriesStroke, SeriesSwatch,
};
pub use self::gauge::{gauge_angle_rad, GlGaugeChart, GlGaugeThreshold};
pub use self::line_area::{
    dashed_segments, GlAreaChart, GlLineChart, GlLineSeries, GlSparklineChart,
};
pub use self::mini_pipeline_graph::{
    GlLinkedPipeline, GlMiniPipelineGraph, GlPipelineJobItem, GlPipelineStage, GlPipelineStatus,
};
pub use self::palette::{DataVizHue, DataVizPalette, DATA_VIZ_STEPS};
pub use self::scatter_heatmap::{
    heatmap_bin_fraction, GlDiscreteScatterChart, GlHeatmap, GlScatterPoint, GlScatterSeries,
    ScatterSymbol,
};
pub use self::single_stat::GlSingleStat;
