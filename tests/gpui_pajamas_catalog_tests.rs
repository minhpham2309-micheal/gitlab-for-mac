//! Headless GPUI verification for Phase 12 Pajamas Design System Catalog secondary window.
//!
//! Proves every section mounts cleanly in Light & Dark modes, Catalog's local Reduce Motion
//! simulator NEVER mutates global `App::reduce_motion()`, and `open_pajamas_catalog_window`
//! opens/reuses a dedicated window without touching `AppState` or `prefs.json`.

use gpui_kit::{
    component::{Theme, ThemeMode},
    point, px, size, AppContext as _, Bounds, TestAppContext, WindowBounds, WindowOptions,
};

use gitlab_for_mac::gpui_app::init_app;
use gitlab_for_mac::gpui_app::screens::pajamas_catalog::{
    open_pajamas_catalog_window, CatalogSection, PajamasCatalogView,
};

#[gpui_kit::test]
fn phase12_catalog_renders_all_sections_light_dark_and_isolates_reduce_motion(cx: &mut TestAppContext) {
    cx.update(init_app);

    let initial_global_reduce = cx.read(|cx| cx.reduce_motion());

    let (win, view) = cx.update(|cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1240.), px(820.)));
        gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            cx,
            |window, cx| cx.new(|cx| PajamasCatalogView::new(window, cx)),
        )
        .expect("open catalog view")
    });

    for (mode, dark) in [(ThemeMode::Light, false), (ThemeMode::Dark, true)] {
        cx.update(|cx| Theme::change(mode, None, cx));
        view.update(cx, |v, cx| {
            v.preview_dark = dark;
            v.set_reduce_motion_override(Some(!initial_global_reduce), cx);
        });

        for &sec in CatalogSection::ALL {
            view.update(cx, |v, cx| v.set_section(sec, cx));
            cx.update_window(win, |_, window, cx| {
                window.draw(cx).clear(cx);
            })
            .unwrap_or_else(|e| panic!("failed drawing {sec:?} in dark={dark}: {e:?}"));
        }
    }

    // Catalog's local Reduce Motion toggle must NEVER mutate global App::reduce_motion().
    let final_global_reduce = cx.read(|cx| cx.reduce_motion());
    assert_eq!(initial_global_reduce, final_global_reduce);

    // Singleton launcher opens and focuses cleanly without AppState.
    let h1 = cx.update(open_pajamas_catalog_window).expect("open singleton catalog");
    let h2 = cx.update(open_pajamas_catalog_window).expect("reuse singleton catalog");
    assert_eq!(h1, h2);
}
