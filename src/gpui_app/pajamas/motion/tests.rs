use crate::gpui_app::pajamas::animated_icons::ALL_ANIMATED_ICON_NAMES;
use crate::gpui_app::pajamas::motion::{
    piecewise_linear,
    presets::drawer_slide_offset_px,
    stroke_path::{rotate_pt, scale_pt, StrokePolyline},
    unclamped_cubic_bezier, DurationToken, MotionContext, PajamasEasing,
};
use crate::gpui_app::pajamas::utilities::{
    confetti::spawn_confetti_particles, format_animated_number, step_confetti_particles,
};

#[test]
fn duration_tokens_match_variables_scss() {
    assert_eq!(DurationToken::Fast.millis(), 100);
    assert_eq!(DurationToken::Medium.millis(), 200);
    assert_eq!(DurationToken::Slow.millis(), 400);
    assert_eq!(DurationToken::Feedback.millis(), 500);
    assert_eq!(DurationToken::Complex.millis(), 600);
    assert_eq!(DurationToken::BrandReveal.millis(), 650);
}

#[test]
fn easing_curves_match_pajamas_and_overshoot_curves() {
    for easing in [
        PajamasEasing::Linear,
        PajamasEasing::DefaultEase,
        PajamasEasing::OutCubic,
        PajamasEasing::EaseInOut,
        PajamasEasing::ExpressiveOvershoot,
    ] {
        assert!((easing.sample(0.0) - 0.0).abs() < 1e-5);
        assert!((easing.sample(1.0) - 1.0).abs() < 1e-5);
    }
    // OutCubic (0.22, 0.61, 0.36, 1.0) rises rapidly in the first half.
    assert!(PajamasEasing::OutCubic.sample(0.5) > 0.72);
    // ExpressiveOvershoot (0.34, 1.56, 0.64, 1.0) genuinely overshoots 1.0.
    let peak = (1..100)
        .map(|i| unclamped_cubic_bezier(0.34, 1.56, 0.64, 1.0, i as f32 / 100.0))
        .fold(0.0_f32, f32::max);
    assert!(peak > 1.08, "expected overshoot > 1.08, got {peak}");
    // Piecewise chevron bounce hits 1.29 at t = 0.16 and settles at 1.0.
    assert!((PajamasEasing::ChevronBounce.sample(0.16) - 1.29).abs() < 1e-4);
    assert!((piecewise_linear(&[(0.0, 0.0), (0.5, 10.0), (1.0, 20.0)], 0.25) - 5.0).abs() < 1e-4);
}

#[test]
fn stroke_polyline_partial_slicing_and_dasharray_math() {
    let poly = StrokePolyline::from_points(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
    assert!((poly.length() - 20.0).abs() < 1e-4);
    let mid = poly.point_at_distance(10.0).expect("mid point");
    assert!((mid.0 - 10.0).abs() < 1e-4 && mid.1.abs() < 1e-4);

    let slice = poly.slice_range(5.0, 15.0);
    assert_eq!(slice.len(), 3);
    assert!((slice[0].0 - 5.0).abs() < 1e-4);
    assert!((slice[2].1 - 5.0).abs() < 1e-4);

    let dashes = poly.dasharray_segments(4.0, 4.0, 0.0);
    assert_eq!(dashes.len(), 3);

    let r = rotate_pt((1.0, 0.0), (0.0, 0.0), std::f32::consts::FRAC_PI_2);
    assert!(r.0.abs() < 1e-5 && (r.1 - 1.0).abs() < 1e-5);
    let s = scale_pt((10.0, 10.0), (8.0, 8.0), 0.5, 2.0);
    assert!((s.0 - 9.0).abs() < 1e-5 && (s.1 - 12.0).abs() < 1e-5);
}

#[test]
fn all_13_animated_icons_registered_and_utilities_pure_math() {
    assert_eq!(ALL_ANIMATED_ICON_NAMES.len(), 13);
    assert_eq!(MotionContext::system().reduce_motion_override, None);
    assert_eq!(MotionContext::reduced().reduce_motion_override, Some(true));
    assert_eq!(MotionContext::allowed().reduce_motion_override, Some(false));
    assert!((drawer_slide_offset_px(400.0, 0.25) - 300.0).abs() < 1e-4);

    assert_eq!(format_animated_number(1234567.89, 2, true), "1,234,567.89");
    assert_eq!(format_animated_number(-4200.0, 0, true), "-4,200");
    assert_eq!(format_animated_number(1234.5, 1, false), "1234.5");

    let initial = spawn_confetti_particles(16, 400.0, 300.0);
    assert_eq!(initial.len(), 16);
    let stepped = step_confetti_particles(&initial, 0.5);
    assert_eq!(stepped.len(), 16);
    assert!(stepped[0].4.a < 1.0 && stepped[0].4.a > 0.0);
}
