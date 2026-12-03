use std::f32::consts::{FRAC_PI_4, TAU};
use std::time::Duration;

use gpui_kit::{
    canvas, div, linear, point, px, rgb, Animation, AnimationExt as _, AnyElement, Bounds,
    ElementId, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels, Styled as _, Window,
};

/// Default CSS color `#ffa50097` (orange with alpha `0x97 / 0xFF`).
pub const DEFAULT_ARC_HEX: u32 = 0xFFA500;
pub const ARC_ALPHA: f32 = 0x97 as f32 / 255.0;

/// Common period of the nested CSS rotations:
/// - outer `.loader`: 1 turn / 1s -> 4 turns per 4s
/// - `:before` (child of `.loader`): 1/1s + 1/2s = 1.5 turns/s -> 6 turns per 4s
/// - `:after`  (child of `.loader`): 1/1s + 1/4s = 1.25 turns/s -> 5 turns per 4s
const CYCLE_DURATION: Duration = Duration::from_secs(4);
const RING_TURNS_PER_CYCLE: [f32; 3] = [4.0, 6.0, 5.0];
const BORDER_RATIO: f32 = 8.0 / 50.0;
const MIN_STROKE_PX: f32 = 1.8;

pub fn default_arc_color() -> Hsla {
    apply_arc_alpha(rgb(DEFAULT_ARC_HEX).into())
}

pub fn apply_arc_alpha(mut color: Hsla) -> Hsla {
    color.a = (color.a * ARC_ALPHA).clamp(0.0, 1.0);
    color
}

/// Center angle (radians, clockwise from 3 o'clock) of each of the 3 rings at normalized cycle `delta`.
pub fn ring_angles(delta: f32) -> [f32; 3] {
    [
        RING_TURNS_PER_CYCLE[0] * TAU * delta,
        RING_TURNS_PER_CYCLE[1] * TAU * delta,
        RING_TURNS_PER_CYCLE[2] * TAU * delta,
    ]
}

/// Stroke thickness scaled proportionally to the reference `8px / 50px` ring ratio.
pub fn ring_stroke_width(diameter: f32) -> f32 {
    (diameter * BORDER_RATIO).max(MIN_STROKE_PX)
}

fn paint_arc_rings(bounds: Bounds<Pixels>, color: Hsla, delta: f32, window: &mut Window) {
    let d: f32 = bounds.size.width.min(bounds.size.height).into();
    if d <= 0.0 {
        return;
    }
    let stroke_w = ring_stroke_width(d).min(d * 0.45);
    let radius = ((d - stroke_w) * 0.5).max(0.5);
    let center = bounds.center();
    let radii = point(px(radius), px(radius));

    for angle in ring_angles(delta) {
        let a0 = angle - FRAC_PI_4;
        let a1 = angle + FRAC_PI_4;
        let start = point(center.x + px(radius * a0.cos()), center.y + px(radius * a0.sin()));
        let end = point(center.x + px(radius * a1.cos()), center.y + px(radius * a1.sin()));
        let mut pb = PathBuilder::stroke(px(stroke_w));
        pb.move_to(start);
        pb.arc_to(radii, px(0.), false, true, end);
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
    }
}

/// Pure-GPUI 3-ring translucent rotating arc loader matching the nested 1s/2s/4s CSS spinner.
pub struct ArcSpinner {
    id: ElementId,
    size: f32,
    color: Hsla,
}

impl Default for ArcSpinner {
    fn default() -> Self {
        Self::new()
    }
}

impl ArcSpinner {
    pub fn new() -> Self {
        Self {
            id: ElementId::Name("arc-spinner".into()),
            size: 20.0,
            color: default_arc_color(),
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    pub fn xsmall(mut self) -> Self {
        self.size = 14.0;
        self
    }

    pub fn small(mut self) -> Self {
        self.size = 18.0;
        self
    }

    pub fn large(mut self) -> Self {
        self.size = 32.0;
        self
    }

    pub fn size_px(mut self, size_px: f32) -> Self {
        self.size = size_px.max(8.0);
        self
    }

    /// Tints all 3 rings with `color` while preserving the `0x97 / 0xFF` translucency for overlap depth.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = apply_arc_alpha(color);
        self
    }
}

impl IntoElement for ArcSpinner {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        let size = self.size;
        let color = self.color;
        let id = self.id;
        div()
            .flex_shrink_0()
            .size(px(size))
            .child(div().size_full().with_animation(
                id,
                Animation::new(CYCLE_DURATION).repeat_synced().with_easing(linear),
                move |el, delta| {
                    el.child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| paint_arc_rings(bounds, color, delta, window),
                        )
                        .size_full(),
                    )
                },
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_ring_angles_match_1s_2s_4s_css_speeds_and_loop_seamlessly() {
        let at_start = ring_angles(0.0);
        let at_quarter = ring_angles(0.25); // t = 1.0s
        let at_end = ring_angles(1.0); // t = 4.0s

        assert_eq!(at_start, [0.0, 0.0, 0.0]);
        assert!((at_quarter[0] - 1.0 * TAU).abs() < 1e-4, "outer ring: 1 turn/s");
        assert!((at_quarter[1] - 1.5 * TAU).abs() < 1e-4, ":before ring: 1 + 0.5 = 1.5 turns/s");
        assert!((at_quarter[2] - 1.25 * TAU).abs() < 1e-4, ":after ring: 1 + 0.25 = 1.25 turns/s");

        for (ix, expected_turns) in [4.0_f32, 6.0, 5.0].into_iter().enumerate() {
            assert!((at_end[ix] - expected_turns * TAU).abs() < 1e-3);
        }
    }

    #[test]
    fn stroke_ratio_and_alpha_match_reference_css() {
        assert!((ring_stroke_width(50.0) - 8.0).abs() < 1e-5);
        assert!(ring_stroke_width(12.0) >= MIN_STROKE_PX);

        let def = default_arc_color();
        assert!((def.a - (0x97 as f32 / 255.0)).abs() < 1e-5);

        let tinted = apply_arc_alpha(rgb(0x1F75CB).into());
        assert!((tinted.a - ARC_ALPHA).abs() < 1e-5);
    }
}
