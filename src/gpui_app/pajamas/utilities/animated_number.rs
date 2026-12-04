//! Pajamas `GlAnimatedNumber` — frame-synced easing counter with locale grouping.

use gpui_kit::{
    base::motion::{transition, ReducedMotion, Transition},
    div, AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Window,
};

use crate::gpui_app::pajamas::motion::{DurationToken, MotionContext, PajamasEasing};

/// Format a numeric value with `decimal_places` and optional thousands grouping (`,`).
pub fn format_animated_number(value: f64, decimal_places: usize, use_grouping: bool) -> String {
    let fixed = format!("{value:.prec$}", prec = decimal_places);
    if !use_grouping {
        return fixed;
    }
    let (neg, rest) = match fixed.strip_prefix('-') {
        Some(stripped) => (true, stripped),
        None => (false, fixed.as_str()),
    };
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let mut grouped = String::with_capacity(int_part.len() + int_part.len() / 3 + 8);
    if neg {
        grouped.push('-');
    }
    let len = int_part.len();
    for (idx, ch) in int_part.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    if let Some(frac) = frac_part {
        grouped.push('.');
        grouped.push_str(frac);
    }
    grouped
}

/// Pajamas animated counter interpolating smoothly to `number` via `OutCubic`.
#[derive(Debug, Clone)]
pub struct GlAnimatedNumber {
    id: ElementId,
    number: f64,
    decimal_places: usize,
    use_grouping: bool,
    duration: DurationToken,
    animate_on_mount: bool,
    prefix: Option<SharedString>,
    suffix: Option<SharedString>,
    motion_ctx: MotionContext,
}

impl GlAnimatedNumber {
    pub fn new(id: impl Into<ElementId>, number: f64) -> Self {
        Self {
            id: id.into(),
            number,
            decimal_places: 0,
            use_grouping: true,
            duration: DurationToken::Complex,
            animate_on_mount: false,
            prefix: None,
            suffix: None,
            motion_ctx: MotionContext::system(),
        }
    }

    pub fn decimal_places(mut self, places: usize) -> Self { self.decimal_places = places.min(6); self }
    pub fn use_grouping(mut self, grouping: bool) -> Self { self.use_grouping = grouping; self }
    pub fn duration(mut self, duration: DurationToken) -> Self { self.duration = duration; self }
    pub fn animate_on_mount(mut self, animate: bool) -> Self { self.animate_on_mount = animate; self }
    pub fn prefix(mut self, prefix: impl Into<SharedString>) -> Self { self.prefix = Some(prefix.into()); self }
    pub fn suffix(mut self, suffix: impl Into<SharedString>) -> Self { self.suffix = Some(suffix.into()); self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }

    pub fn sample_value(&self, window: &mut Window, cx: &mut App) -> f64 {
        let target = self.number as f32;
        if self.motion_ctx.is_reduced(cx) {
            return self.number;
        }
        if self.animate_on_mount {
            let init_id = ElementId::NamedChild(self.id.clone().into(), "mount".into());
            let started = window.use_keyed_state(init_id, cx, |_, _| false);
            if !*started.read(cx) {
                started.update(cx, |v, _| *v = true);
                let _ = transition(
                    self.id.clone(),
                    0.0_f32,
                    Transition::new(std::time::Duration::ZERO),
                    window,
                    cx,
                );
            }
        }
        let policy = Transition::new(self.duration.duration())
            .easing(PajamasEasing::OutCubic.to_gpui_easing())
            .reduced_motion(ReducedMotion::Finish);
        transition(self.id.clone(), target, policy, window, cx) as f64
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let current = self.sample_value(window, cx);
        let formatted = format_animated_number(current, self.decimal_places, self.use_grouping);
        let mut text = String::new();
        if let Some(p) = &self.prefix {
            text.push_str(p.as_ref());
        }
        text.push_str(&formatted);
        if let Some(s) = &self.suffix {
            text.push_str(s.as_ref());
        }
        div().id(self.id).child(text).into_any_element()
    }
}
