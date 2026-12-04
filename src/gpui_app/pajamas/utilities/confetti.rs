//! Pajamas `GlConfetti` 2D particle physics canvas matching `@gitlab/ui/src/utils/confetti`.
//!
//! Disabled cleanly (renders no animation loop or particles) whenever global
//! `App::reduce_motion()` or local [`MotionContext`] requests reduced motion.

use std::time::Duration;

use gpui_kit::{
    canvas, div, linear, point, px, rgb, Animation, AnimationExt as _, AnyElement, App, Bounds,
    ElementId, Hsla, InteractiveElement as _, IntoElement as _, ParentElement as _, PathBuilder,
    Pixels, Styled as _, Window,
};

use crate::gpui_app::pajamas::motion::MotionContext;

/// Official `@gitlab/ui` confetti color palette (Tanuki orange, gold, purple, blue, green).
const CONFETTI_PALETTE: [u32; 5] = [0xFC6D26, 0xFCA326, 0x7759C2, 0x1F75CB, 0x108548];
const GRAVITY: f32 = 420.0;
const DURATION: Duration = Duration::from_millis(2400);

/// One deterministic 2D confetti particle in normalized canvas space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConfettiParticle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub angle: f32,
    pub spin: f32,
    pub size: f32,
    pub color: Hsla,
}

/// Generate `count` deterministic initial confetti particles launched from bottom-center.
pub fn spawn_confetti_particles(count: usize, width: f32, height: f32) -> Vec<ConfettiParticle> {
    let mut out = Vec::with_capacity(count);
    let mut seed: u32 = 0x51A7_C0DE;
    let mut next_f = || -> f32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 8) as f32) / ((1u32 << 24) as f32)
    };
    for idx in 0..count {
        let spread = (next_f() - 0.5) * 2.0;
        let speed_y = -(220.0 + next_f() * 240.0);
        out.push(ConfettiParticle {
            x: width * 0.5 + spread * width * 0.12,
            y: height * 0.85,
            vx: spread * (110.0 + next_f() * 140.0),
            vy: speed_y,
            angle: next_f() * std::f32::consts::TAU,
            spin: (next_f() - 0.5) * 14.0,
            size: 5.0 + next_f() * 4.0,
            color: rgb(CONFETTI_PALETTE[idx % CONFETTI_PALETTE.len()]).into(),
        });
    }
    out
}

/// Evaluate particle positions & fade alpha at elapsed time `t_secs`.
pub fn step_confetti_particles(
    initial: &[ConfettiParticle],
    t_secs: f32,
) -> Vec<(f32, f32, f32, f32, Hsla)> {
    let t = t_secs.max(0.0);
    let fade = (1.0 - (t / DURATION.as_secs_f32()).powi(2)).clamp(0.0, 1.0);
    initial
        .iter()
        .map(|p| {
            let drag = (-0.65 * t).exp();
            let x = p.x + p.vx * t * drag;
            let y = p.y + p.vy * t + 0.5 * GRAVITY * t * t;
            let angle = p.angle + p.spin * t;
            let mut c = p.color;
            c.a *= fade;
            (x, y, angle, p.size, c)
        })
        .collect()
}

fn paint_confetti(bounds: Bounds<Pixels>, count: usize, delta: f32, window: &mut Window) {
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    if w <= 1.0 || h <= 1.0 {
        return;
    }
    let ox: f32 = bounds.origin.x.into();
    let oy: f32 = bounds.origin.y.into();
    let t_secs = delta * DURATION.as_secs_f32();
    let initial = spawn_confetti_particles(count, w, h);
    for (x, y, angle, sz, color) in step_confetti_particles(&initial, t_secs) {
        if color.a <= 0.01 || y > h + 20.0 || y < -20.0 {
            continue;
        }
        let (s, c) = angle.sin_cos();
        let hw = sz * 0.5;
        let hh = sz * 0.28;
        let corners = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
        let mut pb = PathBuilder::fill();
        for (idx, (dx, dy)) in corners.into_iter().enumerate() {
            let pt = point(px(ox + x + dx * c - dy * s), px(oy + y + dx * s + dy * c));
            if idx == 0 { pb.move_to(pt); } else { pb.line_to(pt); }
        }
        pb.close();
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
    }
}

/// Pajamas celebratory confetti burst overlay (auto-disabled under Reduce Motion).
#[derive(Debug, Clone)]
pub struct GlConfetti {
    id: ElementId,
    active: bool,
    particle_count: usize,
    motion_ctx: MotionContext,
}

impl GlConfetti {
    pub fn new(id: impl Into<ElementId>, active: bool) -> Self {
        Self {
            id: id.into(),
            active,
            particle_count: 42,
            motion_ctx: MotionContext::system(),
        }
    }

    pub fn particle_count(mut self, count: usize) -> Self {
        self.particle_count = count.clamp(8, 120);
        self
    }

    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        if !self.active || self.motion_ctx.is_reduced(cx) {
            return div().id(self.id).into_any_element();
        }
        let count = self.particle_count;
        div()
            .id(self.id.clone())
            .size_full()
            .child(div().size_full().with_animation(
                ElementId::NamedChild(self.id.into(), "burst".into()),
                Animation::new(DURATION).with_easing(linear),
                move |el, delta| {
                    el.child(
                        canvas(|_, _, _| {}, move |b, _, w, _| paint_confetti(b, count, delta, w))
                            .size_full(),
                    )
                },
            ))
            .into_any_element()
    }
}
