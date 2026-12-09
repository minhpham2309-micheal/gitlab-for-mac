use crate::gpui_app::pajamas::loading::{
    dots_loader::{dot_diameter_px, dots_scale_at, dots_total_width_px},
    progress_bar::PROGRESS_DEFAULT_HEIGHT_PX,
    skeleton_loader::{
        skeleton_sweep_fraction, SKELETON_DEFAULT_LINE_HEIGHT_PX, SKELETON_DEFAULT_LINE_SPACING_PX,
        SKELETON_DEFAULT_WIDTHS, SKELETON_ITERATIONS, SKELETON_TOTAL_DURATION,
    },
    GlLoadingColor, GlLoadingIcon, GlLoadingSize, GlProgressBar, GlProgressSize, GlProgressVariant,
};

#[test]
fn loading_sizes_dots_skeleton_sweeps_and_progress_math() {
    assert_eq!(GlLoadingSize::Sm.raw_px(), 16.0);
    assert_eq!(GlLoadingSize::Md.raw_px(), 24.0);
    assert_eq!(GlLoadingSize::Lg.raw_px(), 32.0);
    assert_eq!(GlLoadingSize::Xl.raw_px(), 64.0);
    assert_eq!(GlLoadingSize::Sm.spinner_stroke_px(), 2.0);
    assert_eq!(GlLoadingSize::Md.spinner_stroke_px(), 3.0);
    assert_eq!(GlLoadingSize::Lg.spinner_stroke_px(), 3.0);
    assert_eq!(GlLoadingSize::Xl.spinner_stroke_px(), 4.0);
    assert!(GlLoadingIcon::animates_under_reduce_motion());

    let (dark_tr, dark_seg) = GlLoadingIcon::resolve_spinner_colors(GlLoadingColor::Dark, false);
    let (light_tr, light_seg) = GlLoadingIcon::resolve_spinner_colors(GlLoadingColor::Light, false);
    assert_ne!(dark_tr, light_tr);
    assert_ne!(dark_seg, light_seg);

    assert_eq!(dot_diameter_px(GlLoadingSize::Sm), 6.0);
    assert_eq!(dot_diameter_px(GlLoadingSize::Md), 8.0);
    assert_eq!(dot_diameter_px(GlLoadingSize::Lg), 12.0);
    assert_eq!(dot_diameter_px(GlLoadingSize::Xl), 16.0);
    assert_eq!(dots_total_width_px(GlLoadingSize::Lg), 48.0);
    assert_eq!(dots_scale_at(0.0), 0.0);
    assert!((dots_scale_at(0.4) - 1.0).abs() < 1e-4);
    assert_eq!(dots_scale_at(0.85), 0.0);

    assert_eq!(SKELETON_ITERATIONS, 3);
    assert_eq!(SKELETON_TOTAL_DURATION.as_millis(), 7_500);
    assert_eq!(SKELETON_DEFAULT_LINE_HEIGHT_PX, 10.0);
    assert_eq!(SKELETON_DEFAULT_LINE_SPACING_PX, 4.0);
    assert_eq!(SKELETON_DEFAULT_WIDTHS, [0.65, 1.0, 0.85]);
    assert!(skeleton_sweep_fraction(0.0).is_some());
    assert!(skeleton_sweep_fraction(0.5).is_some());
    assert!(skeleton_sweep_fraction(1.0).is_none());

    assert_eq!(GlProgressSize::Sm.height_px(), 4.0);
    assert_eq!(GlProgressSize::Md.height_px(), 8.0);
    assert_eq!(GlProgressSize::Lg.height_px(), 12.0);
    assert_eq!(GlProgressBar::new("pb0", 50.0).height_px(), PROGRESS_DEFAULT_HEIGHT_PX);
    assert_eq!(GlProgressBar::new("pbh", 50.0).height(22.0).height_px(), 22.0);
    assert!((GlProgressBar::new("pb", 75.0).max(150.0).target_fraction() - 0.5).abs() < 1e-5);
    assert!((GlProgressBar::new("pb2", 200.0).max(100.0).target_fraction() - 1.0).abs() < 1e-5);

    assert_ne!(GlProgressVariant::Default.color(false), GlProgressVariant::Default.color(true));
    assert_ne!(GlProgressVariant::Default.color(false), GlProgressVariant::Info.color(false));
    assert_ne!(GlProgressVariant::Success.color(true), GlProgressVariant::Danger.color(true));
}
