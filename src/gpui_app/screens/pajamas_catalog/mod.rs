//! Dedicated offline Pajamas Design System Catalog secondary window (Phase 12).
//!
//! Lazily opened via `open_pajamas_catalog_window(cx)` with zero `AppState`/`GitLab`
//! dependencies, zero `prefs.json` tab mutation, and a locally scoped `MotionContext`
//! override that never mutates global `App::reduce_motion()`.

pub mod charts_patterns_views;
pub mod components_views;
pub mod foundations_views;
pub mod motion_views;
pub mod overlays_forms_views;

use std::rc::Rc;

use gpui_kit::{
    component::{grid_layout::GridLayoutState, input::{InputState, TextareaState}},
    div, point, px, size, AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, Context,
    Entity, Global, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, WindowBounds, WindowOptions,
};

use crate::gpui_app::pajamas::components::{
    GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize, GlNavItem, GlTreeNode, GlTreeState,
};
use crate::gpui_app::pajamas::dashboards::{GlDashboardLayout, GlDashboardTile};
use crate::gpui_app::pajamas::foundations::{FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::motion::{presets::enter_fade_slide_y, DurationToken, MotionContext};
use crate::gpui_app::pajamas::patterns::ObfuscatedSecretState;
use crate::gpui_app::pajamas::search::GlSearchBoxByType;
use crate::gpui_app::pajamas::tokens::{ActivePajamasTokens as _, PajamasTokens};
use crate::gpui_app::pajamas_theme::preview_pajamas_mode;

use self::{
    charts_patterns_views::{render_charts_and_dashboards_section, render_objects_content_a11y_section, render_patterns_and_duo_section},
    components_views::{render_components_core_section, render_components_messaging_section},
    foundations_views::{render_colors_and_type_section, render_icons_section, render_illustrations_section, render_logos_and_files_section, render_tokens_section},
    motion_views::{render_motion_section, MotionPreviewState},
    overlays_forms_views::{render_forms_and_table_section, render_overlays_and_nav_section},
};

/// Sidebar categories mirroring `https://design.gitlab.com/` navigation hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CatalogSection {
    #[default] Tokens, ColorsAndType, Icons, Illustrations, LogosAndFiles,
    MotionAndAnimatedIcons, ComponentsCore, ComponentsMessaging, OverlaysAndNav,
    FormsAndTable, ChartsAndDashboards, PatternsAndDuo, ObjectsContentA11y,
}

impl CatalogSection {
    pub const ALL: &'static [Self] = &[
        Self::Tokens, Self::ColorsAndType, Self::Icons, Self::Illustrations, Self::LogosAndFiles,
        Self::MotionAndAnimatedIcons, Self::ComponentsCore, Self::ComponentsMessaging,
        Self::OverlaysAndNav, Self::FormsAndTable, Self::ChartsAndDashboards,
        Self::PatternsAndDuo, Self::ObjectsContentA11y,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tokens => "Tokens (1,120)",
            Self::ColorsAndType => "Colors, Type & Elevation",
            Self::Icons => "Icons (511)",
            Self::Illustrations => "Illustrations (253)",
            Self::LogosAndFiles => "Logos & File Icons",
            Self::MotionAndAnimatedIcons => "Motion & Animated Icons",
            Self::ComponentsCore => "Components · Core & Socks",
            Self::ComponentsMessaging => "Components · Messaging",
            Self::OverlaysAndNav => "Overlays, Nav & Search",
            Self::FormsAndTable => "Forms (16/16) & Tables",
            Self::ChartsAndDashboards => "Charts & Dashboards",
            Self::PatternsAndDuo => "Patterns & Duo UI Kit",
            Self::ObjectsContentA11y => "Objects, Content & A11y",
        }
    }
}

struct PajamasCatalogWindowSlot(Option<AnyWindowHandle>);
impl Global for PajamasCatalogWindowSlot {}

/// Lazily open (or focus if already open) the dedicated offline Pajamas Catalog window.
pub fn open_pajamas_catalog_window(cx: &mut App) -> Option<AnyWindowHandle> {
    if let Some(slot) = cx.try_global::<PajamasCatalogWindowSlot>()
        && let Some(existing) = slot.0
        && existing.update(cx, |_, window, _| window.activate_window()).is_ok()
    {
        return Some(existing);
    }
    let bounds = Bounds::new(point(px(80.0), px(64.0)), size(px(1240.0), px(820.0)));
    let opts = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
    let (handle, _view) = gpui_kit::open_window(opts, cx, |w, cx| cx.new(|cx| PajamasCatalogView::new(w, cx))).ok()?;
    cx.set_global(PajamasCatalogWindowSlot(Some(handle)));
    Some(handle)
}

/// Strictly offline Storybook-equivalent Pajamas Design System Catalog root view.
pub struct PajamasCatalogView {
    pub section: CatalogSection,
    pub preview_dark: bool,
    /// Locally scoped Reduce Motion override (NEVER mutates `App::reduce_motion()`).
    pub reduce_motion_override: Option<bool>,
    pub anim_toggled: bool,
    pub confetti_gen: u64,
    search_input: Entity<InputState>,
    form_text_input: Entity<InputState>,
    form_pass_input: Entity<InputState>,
    form_area_input: Entity<TextareaState>,
    tree_state: Entity<GlTreeState>,
    grid_state: Entity<GridLayoutState>,
    secret_state: ObfuscatedSecretState,
}

impl PajamasCatalogView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let areas = vec![
            GlDashboardTile::new("dp-1", 0, 0, 6, 1, div()).to_grid_area(),
            GlDashboardTile::new("dp-2", 6, 0, 6, 1, div()).to_grid_area(),
        ];
        let src_node = GlTreeNode::branch("src", "src")
            .children(vec![GlTreeNode::leaf("lib", "lib.rs"), GlTreeNode::leaf("main", "main.rs")]);
        Self {
            section: CatalogSection::Tokens,
            preview_dark: cx.pajamas_is_dark(),
            reduce_motion_override: None,
            anim_toggled: false,
            confetti_gen: 0,
            search_input: cx.new(|cx| InputState::new(window, cx).placeholder("Filter tokens, icons, illustrations…")),
            form_text_input: cx.new(|cx| InputState::new(window, cx).placeholder("gitlab-org/gitlab-for-mac")),
            form_pass_input: cx.new(|cx| InputState::new(window, cx).placeholder("aaaaaaaaaaaa")),
            form_area_input: cx.new(|cx| TextareaState::new(window, cx).placeholder("Describe changes…")),
            tree_state: cx.new(|_| GlTreeState::new(vec![src_node, GlTreeNode::leaf("cargo", "Cargo.toml")])),
            grid_state: GlDashboardLayout::new_state(areas, true, cx),
            secret_state: ObfuscatedSecretState::new("aaaaaaaaaaaa"),
        }
    }
    pub fn set_section(&mut self, section: CatalogSection, cx: &mut Context<Self>) { self.section = section; cx.notify(); }
    pub fn set_reduce_motion_override(&mut self, value: Option<bool>, cx: &mut Context<Self>) { self.reduce_motion_override = value; cx.notify(); }

    fn render_body(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (query, dark, view) = (self.search_input.read(cx).value().to_string(), self.preview_dark, cx.entity().clone());
        match self.section {
            CatalogSection::Tokens => render_tokens_section(&query, dark, cx),
            CatalogSection::ColorsAndType => render_colors_and_type_section(dark, cx),
            CatalogSection::Icons => render_icons_section(&query, dark, cx),
            CatalogSection::Illustrations => render_illustrations_section(&query, dark, cx),
            CatalogSection::LogosAndFiles => render_logos_and_files_section(&query, dark, cx),
            CatalogSection::MotionAndAnimatedIcons => {
                let (v1, v2) = (view.clone(), view);
                render_motion_section(
                    MotionPreviewState { dark, toggled: self.anim_toggled, confetti_gen: self.confetti_gen, reduce_override: self.reduce_motion_override },
                    Rc::new(move |_, _, cx| v1.update(cx, |s, cx| { s.anim_toggled = !s.anim_toggled; cx.notify(); })),
                    Rc::new(move |_, _, cx| v2.update(cx, |s, cx| { s.confetti_gen = s.confetti_gen.wrapping_add(1); cx.notify(); })),
                    window, cx,
                )
            }
            CatalogSection::ComponentsCore => render_components_core_section(dark, self.anim_toggled, window, cx),
            CatalogSection::ComponentsMessaging => render_components_messaging_section(self.reduce_motion_override, window, cx),
            CatalogSection::OverlaysAndNav => render_overlays_and_nav_section(&self.tree_state, &self.search_input, window, cx),
            CatalogSection::FormsAndTable => render_forms_and_table_section(&self.form_text_input, &self.form_pass_input, &self.form_area_input, window, cx),
            CatalogSection::ChartsAndDashboards => render_charts_and_dashboards_section(&self.grid_state, window, cx),
            CatalogSection::PatternsAndDuo => render_patterns_and_duo_section(&self.secret_state, window, cx),
            CatalogSection::ObjectsContentA11y => render_objects_content_a11y_section(dark, window, cx),
        }
    }
}

impl Render for PajamasCatalogView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active_dark = cx.pajamas_is_dark();
        self.preview_dark = active_dark;
        let (t, view) = (PajamasTokens::for_mode(active_dark), cx.entity().clone());
        let mut nav = div().w(px(236.0)).h_full().p(px(SpacingScale::S3)).bg(t.bg_subtle.hsla())
            .border_r_1().border_color(t.border_subtle.hsla()).flex().flex_col().gap(px(2.0))
            .child(div().px(px(SpacingScale::S2)).pb(px(SpacingScale::S2)).text_size(TypeScale::S300.px())
                .font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child("Pajamas Catalog"));
        for &sec in CatalogSection::ALL {
            let v = view.clone();
            nav = nav.child(GlNavItem::new(format!("cat-nav-{sec:?}"), sec.label()).active(self.section == sec)
                .on_click(move |_, _, cx| v.update(cx, |s, cx| s.set_section(sec, cx))).render(window, cx));
        }
        let rm_label = match self.reduce_motion_override { None => "Motion: System", Some(true) => "Motion: Reduced (Local)", Some(false) => "Motion: Full (Local)" };
        let (v_rm, v_th) = (view.clone(), view);
        let topbar = div().w_full().px(px(SpacingScale::S4)).py(px(SpacingScale::S3))
            .border_b_1().border_color(t.border_subtle.hsla()).bg(t.bg_default.hsla())
            .flex().items_center().justify_between().gap(px(SpacingScale::S3))
            .child(div().w(px(300.0)).child(GlSearchBoxByType::new("cat-filter", self.search_input.clone()).render(cx)))
            .child(div().flex().items_center().gap(px(SpacingScale::S2))
                .child(GlBadge::new("cat-off").label("Offline Fixtures").variant(GlBadgeVariant::Neutral).render(cx))
                .child(GlButton::new("cat-rm-btn").label(rm_label).category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                    .on_click(move |_, _, cx| v_rm.update(cx, |s, cx| s.set_reduce_motion_override(match s.reduce_motion_override { None => Some(true), Some(true) => Some(false), Some(false) => None }, cx))).render(cx))
                .child(GlButton::new("cat-th-btn").label(if active_dark { "Preview: Dark" } else { "Preview: Light" })
                    .category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                    .on_click(move |_, _, cx| { let next = !cx.pajamas_is_dark(); preview_pajamas_mode(next, cx); v_th.update(cx, |s, cx| { s.preview_dark = next; cx.notify(); }); }).render(cx)));
        let raw_body = self.render_body(window, cx);
        let body = if MotionContext::with_override(self.reduce_motion_override).is_reduced(cx) { raw_body }
            else { enter_fade_slide_y(gpui_kit::SharedString::from(format!("cat-sec-{:?}", self.section)), div().relative().child(raw_body), 8.0, DurationToken::Medium, cx) };
        div().size_full().flex().bg(t.bg_default.hsla()).text_color(t.text_default.hsla())
            .child(nav).child(div().flex_1().h_full().flex().flex_col().min_w_0().child(topbar)
                .child(div().id("cat-scroll").flex_1().overflow_y_scroll().p(px(SpacingScale::S5)).child(body)))
    }
}
