//! Pajamas `GlTree` built on GPUI `uniform_list` with lazy branch loading & selection preservation.

use std::rc::Rc;

use gpui_kit::{
    div, prelude::FluentBuilder as _, px, uniform_list, AnyElement, App, ElementId, Entity,
    FocusHandle, InteractiveElement as _, IntoElement as _, KeyDownEvent, ParentElement as _,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedChevronRightDownIcon};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, FontWeightToken, GlFileIcon, GlIcon, GlIconSize, SpacingScale,
    TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::avatar::{GlAvatar, GlAvatarSize};
use super::tree_model::{GlTreeExpandAction, GlTreeFlatRow, GlTreeKeyOutcome, GlTreeState};
use super::{child_id, keyed_focus_handle};

type NodeCb = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Virtualized Pajamas hierarchical tree built directly on `uniform_list`.
pub struct GlTree {
    id: ElementId,
    state: Entity<GlTreeState>,
    row_height_px: f32,
    focus_handle: Option<FocusHandle>,
    on_select: Option<NodeCb>,
    on_expand: Option<NodeCb>,
}

impl GlTree {
    pub fn new(id: impl Into<ElementId>, state: Entity<GlTreeState>) -> Self {
        Self { id: id.into(), state, row_height_px: 30.0, focus_handle: None, on_select: None, on_expand: None }
    }
    pub fn row_height(mut self, height_px: f32) -> Self { self.row_height_px = height_px.max(22.0); self }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn on_select(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    /// Emitted whenever a branch expands (including unloaded lazy branches with empty `children`).
    pub fn on_expand(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_expand = Some(Rc::new(f));
        self
    }

    pub fn render_focusable(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let fh = keyed_focus_handle(&self.id, "tree-fh", self.focus_handle.take(), window, cx);
        self.focus_handle(fh).render(cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let rows: Vec<GlTreeFlatRow> = self.state.read(cx).flatten_visible();
        let selected_id = self.state.read(cx).selected_id().cloned();
        let row_ctx = TreeRowCtx {
            base_id: self.id.clone(),
            row_h: self.row_height_px,
            state: self.state.clone(),
            tree_focus: self.focus_handle.clone(),
            on_select: self.on_select.clone(),
            on_expand: self.on_expand.clone(),
        };
        let (state_keys, on_sel_keys, on_exp_keys) = (self.state, self.on_select, self.on_expand);

        let list = uniform_list(child_id(&self.id, "list"), rows.len(), move |range, window, cx| {
            range
                .map(|ix| {
                    let row = &rows[ix];
                    let sel = selected_id.as_ref().is_some_and(|s| s == &row.id);
                    render_row(&row_ctx, row, sel, window, cx)
                })
                .collect()
        })
        .flex_1().size_full();

        let mut root = div()
            .id(self.id).role(Role::Tree).rounded(BorderRadius::Lg.px()).flex().flex_col().size_full()
            .focus(move |s| s.shadow(FocusRing::shadows(dark)))
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                let key = ev.keystroke.key.to_ascii_lowercase();
                let outcome = state_keys.update(cx, |st, cx| {
                    let res = st.handle_key(&key);
                    if res.is_some() { cx.notify(); }
                    res
                });
                if let Some(out) = outcome {
                    match out {
                        GlTreeKeyOutcome::Selected(id) => if let Some(cb) = &on_sel_keys { cb(&id, w, cx); },
                        GlTreeKeyOutcome::Expand(
                            GlTreeExpandAction::Expanded(id) | GlTreeExpandAction::NeedsLoad(id),
                        ) => if let Some(cb) = &on_exp_keys { cb(&id, w, cx); },
                        GlTreeKeyOutcome::Expand(_) => {}
                    }
                    cx.stop_propagation();
                }
            })
            .child(list);
        if let Some(fh) = &self.focus_handle { root = root.track_focus(fh); }
        root.into_any_element()
    }
}

struct TreeRowCtx {
    base_id: ElementId,
    row_h: f32,
    state: Entity<GlTreeState>,
    tree_focus: Option<FocusHandle>,
    on_select: Option<NodeCb>,
    on_expand: Option<NodeCb>,
}

fn render_row(
    ctx: &TreeRowCtx,
    row: &GlTreeFlatRow,
    is_selected: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    // Key row identity by stable node ID rather than flat index so expand/collapse preserves focus & animations.
    let rid = child_id(&ctx.base_id, format!("row-{}", row.id));
    let fh = keyed_focus_handle(&rid, "fh", None, window, cx);
    let hover_bg = if is_selected { t.bg_strong.hsla() } else { t.bg_subtle.hsla() };
    let mut line = div()
        .id(rid.clone()).role(Role::TreeItem).aria_selected(is_selected).track_focus(&fh)
        .when(row.is_branch, |d| d.aria_expanded(row.expanded))
        .h(px(ctx.row_h)).w_full().flex().items_center().gap(px(SpacingScale::S2))
        .pr(px(SpacingScale::S3)).rounded(BorderRadius::Md.px()).cursor_pointer()
        .when(is_selected, |d| d.bg(t.bg_strong.hsla()))
        .hover(move |s| s.bg(hover_bg))
        .focus(move |s| s.shadow(FocusRing::shadows(dark)));

    for _ in 0..row.depth {
        line = line.child(
            div().w(px(16.0)).h_full().flex().justify_center()
                .child(div().w(px(1.0)).h_full().bg(t.border_subtle.hsla())),
        );
    }

    let lead = if row.is_branch {
        let ind: AnyElement = if row.loading {
            GlLoadingIcon::new(child_id(&rid, "spin")).size(GlLoadingSize::Sm).render(cx)
        } else {
            GlAnimatedChevronRightDownIcon::new(
                AnimatedIconProps::new(child_id(&rid, "chev"), row.expanded)
                    .size(GlIconSize::Px12).color(t.icon_subtle.hsla()),
            )
            .render(window, cx).into_any_element()
        };
        div().w(px(16.0)).flex().items_center().justify_center().child(ind)
    } else {
        div().w(px(16.0))
    };
    line = line.child(lead);

    if let Some(fp) = &row.file_path { line = line.child(GlFileIcon::for_path(fp).size(16.0).build()); }
    if let Some(icon) = &row.icon {
        line = line.child(GlIcon::new(icon.clone()).size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx));
    }
    if let Some(av) = &row.avatar_label {
        line = line.child(GlAvatar::new(av.clone()).size(GlAvatarSize::Px16).render(None, cx));
    }

    line = line.child(
        div().text_size(TypeScale::S300.px())
            .text_color(if is_selected { t.text_strong.hsla() } else { t.text_default.hsla() })
            .when(is_selected, |d| d.font_weight(FontWeightToken::Bold.weight()))
            .truncate().child(row.label.clone()),
    );
    if let Some(desc) = &row.description {
        line = line.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).truncate().child(desc.clone()));
    }

    let (id_click, is_branch, st_click) = (row.id.clone(), row.is_branch, ctx.state.clone());
    let (on_sel, on_exp, tree_fh) = (ctx.on_select.clone(), ctx.on_expand.clone(), ctx.tree_focus.clone());
    line.on_click(move |_, w, cx| {
        if let Some(tfh) = &tree_fh { tfh.focus(w, cx); } else { fh.focus(w, cx); }
        let act = st_click.update(cx, |st, cx| {
            st.select(id_click.clone());
            let act = if is_branch { st.toggle_expand(&id_click) } else { GlTreeExpandAction::NotABranch };
            cx.notify();
            act
        });
        if let Some(cb) = &on_sel { cb(&id_click, w, cx); }
        if matches!(act, GlTreeExpandAction::Expanded(_) | GlTreeExpandAction::NeedsLoad(_))
            && let Some(cb) = &on_exp
        {
            cb(&id_click, w, cx);
        }
    })
    .into_any_element()
}
