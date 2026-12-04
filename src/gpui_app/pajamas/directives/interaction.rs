//! Pajamas interaction directives (`v-gl-hover-load`, `v-gl-outside`, `v-gl-resize-observer`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    base::ElementExt, App, Bounds, InteractiveElement, MouseDownEvent, Pixels,
    StatefulInteractiveElement, Window,
};

/// Default hover-intent delay in milliseconds matching Pajamas `v-gl-hover-load`.
pub const DEFAULT_HOVER_LOAD_DELAY_MS: u64 = 150;

/// Pajamas `v-gl-hover-load` directive: fires prefetch callback after hover intent delay,
/// cancelling automatically if the pointer leaves before the delay elapses.
pub trait HoverLoadExt: StatefulInteractiveElement + Sized {
    fn gl_hover_load(
        self,
        delay_ms: u64,
        on_load: impl Fn(&mut App) + 'static,
    ) -> Self {
        let on_load = Rc::new(on_load);
        let generation = Rc::new(Cell::new(0u64));
        let delay = Duration::from_millis(delay_ms);

        self.on_hover(move |hovered, window, cx| {
            let next_gen = generation.get().wrapping_add(1);
            generation.set(next_gen);
            if !*hovered {
                return;
            }
            let gen_ref = generation.clone();
            let cb = on_load.clone();
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(delay).await;
                    if gen_ref.get() == next_gen {
                        let _ = cx.update(|_, cx| cb(cx));
                    }
                })
                .detach();
        })
    }
}

impl<E: StatefulInteractiveElement> HoverLoadExt for E {}

/// Pajamas `v-gl-outside` directive: invokes callback on mouse-down outside element bounds.
pub trait OutsideClickExt: InteractiveElement + Sized {
    fn gl_outside_click(
        self,
        on_outside: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_mouse_down_out(on_outside)
    }
}

impl<E: InteractiveElement> OutsideClickExt for E {}

/// Pajamas `v-gl-resize-observer` directive: reports container `(width_px, height_px)` changes.
pub trait ResizeObserverExt: ElementExt + Sized {
    fn gl_resize_observer(
        self,
        on_resize: impl Fn(f32, f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        let last_size: Rc<RefCell<Option<(f32, f32)>>> = Rc::new(RefCell::new(None));
        self.on_prepaint(move |bounds: Bounds<Pixels>, window, cx| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let mut slot = last_size.borrow_mut();
            let changed = match *slot {
                Some((pw, ph)) => (pw - w).abs() > 0.5 || (ph - h).abs() > 0.5,
                None => true,
            };
            if changed {
                *slot = Some((w, h));
                drop(slot);
                on_resize(w, h, window, cx);
            }
        })
    }
}

impl<E: ElementExt> ResizeObserverExt for E {}
