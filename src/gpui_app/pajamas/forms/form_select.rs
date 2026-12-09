//! Pajamas `GlFormSelect` wrapping `gpui_kit::component::select::Select`
//! with disabled options and optgroup support.

use gpui_kit::{
    component::{
        select::{SearchableVec, Select, SelectDelegate, SelectGroup, SelectItem, SelectState},
        FocusableExt as _, IndexPath, Sizable as _,
    },
    div, px, AnyElement, App, AppContext as _, ElementId, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::TypeScale;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::{apply_control_frame, ControlFrameOpts, FormControlColors, FormInputWidth, ValidationState};

/// Optgroup container for [`GlFormSelect::new_grouped_state`].
pub type GlSelectGroup = SelectGroup<GlSelectOption>;

/// Select option implementing `gpui_kit::component::select::SelectItem` with disabled & optgroup metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlSelectOption {
    pub value: SharedString,
    pub label: SharedString,
    pub disabled: bool,
    pub group: Option<SharedString>,
}

impl GlSelectOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { value: value.into(), label: label.into(), disabled: false, group: None }
    }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn group(mut self, g: impl Into<SharedString>) -> Self { self.group = Some(g.into()); self }
}

impl SelectItem for GlSelectOption {
    type Value = SharedString;
    fn title(&self) -> SharedString { self.label.clone() }
    fn value(&self) -> &Self::Value { &self.value }
    fn disabled(&self) -> bool { self.disabled }
}

/// Pajamas styled dropdown select wrapping `gpui_kit::component::select::Select`.
#[derive(IntoElement)]
pub struct GlFormSelect<D: SelectDelegate + 'static = SearchableVec<GlSelectOption>>
where
    <D::Item as SelectItem>::Value: PartialEq + Clone,
{
    id: ElementId,
    state: Entity<SelectState<D>>,
    placeholder: SharedString,
    width: FormInputWidth,
    validation: ValidationState,
    disabled: bool,
    cleanable: bool,
}

impl GlFormSelect<SearchableVec<GlSelectOption>> {
    /// Construct a flat `SelectState` initialized with `options` and optional initial row index.
    pub fn new_state(
        options: Vec<GlSelectOption>,
        selected_row: Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<SelectState<SearchableVec<GlSelectOption>>> {
        let ix = selected_row.map(IndexPath::new);
        cx.new(|cx| SelectState::new(SearchableVec::new(options), ix, window, cx))
    }

    /// Construct a sectioned optgroup `SelectState` from named [`GlSelectGroup`]s.
    pub fn new_grouped_state(
        groups: Vec<GlSelectGroup>,
        selected: Option<IndexPath>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<SelectState<SearchableVec<GlSelectGroup>>> {
        cx.new(|cx| SelectState::new(SearchableVec::new(groups), selected, window, cx))
    }
}

impl<D: SelectDelegate + 'static> GlFormSelect<D>
where
    <D::Item as SelectItem>::Value: PartialEq + Clone,
{
    pub fn new(id: impl Into<ElementId>, state: Entity<SelectState<D>>) -> Self {
        Self {
            id: id.into(),
            state,
            placeholder: "Select...".into(),
            width: FormInputWidth::Full,
            validation: ValidationState::Neutral,
            disabled: false,
            cleanable: false,
        }
    }
    pub fn placeholder(mut self, p: impl Into<SharedString>) -> Self { self.placeholder = p.into(); self }
    pub fn width(mut self, w: FormInputWidth) -> Self { self.width = w; self }
    pub fn validation(mut self, v: ValidationState) -> Self { self.validation = v; self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
    pub fn cleanable(mut self, c: bool) -> Self { self.cleanable = c; self }

    pub fn render(self, _cx: &App) -> AnyElement {
        self.into_any_element()
    }
}

impl<D: SelectDelegate + 'static> RenderOnce for GlFormSelect<D>
where
    <D::Item as SelectItem>::Value: PartialEq + Clone,
{
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.pajamas_is_dark();
        let c = FormControlColors::resolve(dark);
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let wrap = self.width.apply_max_width(apply_control_frame(
            div().id(self.id.clone()).h(px(32.0)).flex().items_center().text_size(TypeScale::S300.px()),
            c,
            ControlFrameOpts { dark, validation: self.validation, disabled: self.disabled, focused, ..Default::default() },
        ));
        wrap.child(
            div().flex_1().min_w_0().child(
                Select::new(&self.state)
                    .id(ElementId::NamedChild(self.id.into(), "sel".into()))
                    .placeholder(self.placeholder)
                    .disabled(self.disabled)
                    .cleanable(self.cleanable)
                    .appearance(false)
                    .focus_ring(false)
                    .small(),
            ),
        )
    }
}
