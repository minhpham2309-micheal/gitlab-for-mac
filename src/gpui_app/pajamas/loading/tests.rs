use crate::gpui_app::pajamas::loading::{
    skeleton_loader::{skeleton_sweep_fraction, SKELETON_ITERATIONS, SKELETON_TOTAL_DURATION},
    GlLoadingSize, GlProgressBar, GlProgressSize, GlProgressVariant,
};

#[test]
fn loading_sizes_skeleton_sweeps_and_progress_math() {
    assert_eq!(GlLoadingSize::Sm.raw_px(), 16.0);
    assert_eq!(GlLoadingSize::Md.raw_px(), 24.0);
    assert_eq!(GlLoadingSize::Lg.raw_px(), 32.0);
    assert_eq!(GlLoadingSize::Xl.raw_px(), 64.0);

    assert_eq!(SKELETON_ITERATIONS, 3);
    assert_eq!(SKELETON_TOTAL_DURATION.as_millis(), 7_500);
    assert!(skeleton_sweep_fraction(0.0).is_some());
    assert!(skeleton_sweep_fraction(0.5).is_some());
    assert!(skeleton_sweep_fraction(1.0).is_none());

    assert_eq!(GlProgressSize::Sm.height_px(), 4.0);
    assert_eq!(GlProgressSize::Md.height_px(), 8.0);
    assert_eq!(GlProgressSize::Lg.height_px(), 12.0);
    assert!((GlProgressBar::new("pb", 75.0).max(150.0).target_fraction() - 0.5).abs() < 1e-5);
    assert!((GlProgressBar::new("pb2", 200.0).max(100.0).target_fraction() - 1.0).abs() < 1e-5);

    assert_ne!(
        GlProgressVariant::Success.color(true),
        GlProgressVariant::Danger.color(true)
    );
}
