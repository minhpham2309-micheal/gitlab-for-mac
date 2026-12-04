//! Unit tests for Phase 9 charts: 55 data-viz tokens, dashed segments, stacked totals, heatmap, gauge.

use std::f32::consts::PI;

use gpui_kit::{point, px};

use super::{
    compute_series_stats, dashed_segments, gauge_angle_rad, heatmap_bin_fraction,
    stacked_column_totals, DataVizHue, DataVizPalette, GlStackedSeries,
};

#[test]
fn data_viz_palette_compiles_all_55_tokens_and_cycles_cleanly() {
    assert_eq!(DataVizPalette::compiled_token_count(false), 55);
    assert_eq!(DataVizPalette::compiled_token_count(true), 55);
    assert_eq!(DataVizPalette::categorical(0, false), DataVizPalette::categorical(11, false));
    assert_ne!(DataVizPalette::sequential(DataVizHue::Blue, 0.0, false), DataVizPalette::sequential(DataVizHue::Blue, 1.0, false));
    assert_ne!(DataVizPalette::diverging(-0.8, false), DataVizPalette::diverging(0.8, false));
}

#[test]
fn dashed_line_stacked_totals_heatmap_bin_stats_and_gauge_math() {
    let pts = vec![point(px(0.0), px(0.0)), point(px(100.0), px(0.0))];
    let segs = dashed_segments(&pts, 6.0, 4.0);
    assert_eq!(segs.len(), 10);

    let series = vec![
        GlStackedSeries::new("A", vec![10.0, 20.0]),
        GlStackedSeries::new("B", vec![5.0, 15.0]),
    ];
    assert_eq!(stacked_column_totals(2, &series), vec![15.0, 35.0]);

    let stats = compute_series_stats(&[2.0, 6.0, 4.0]).unwrap();
    assert_eq!((stats.min, stats.max, stats.avg, stats.current), (2.0, 6.0, 4.0, 4.0));

    assert!((heatmap_bin_fraction(5.0, 0.0, 10.0) - 0.5).abs() < 1e-4);
    assert!((heatmap_bin_fraction(10.0, 10.0, 10.0) - 0.5).abs() < 1e-4);

    assert!((gauge_angle_rad(0.0, 0.0, 100.0) - PI).abs() < 1e-4);
    assert!((gauge_angle_rad(50.0, 0.0, 100.0) - PI * 0.5).abs() < 1e-4);
    assert!(gauge_angle_rad(100.0, 0.0, 100.0).abs() < 1e-4);
}
