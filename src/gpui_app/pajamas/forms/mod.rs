//! Pajamas Form Elements (16/16 complete with Token/Search/Filter) & Multi-Step Form Template.

pub mod choice_controls;
pub mod datepicker;
pub mod daterange_picker;
pub mod form_combobox;
pub mod form_fields;
pub mod form_group;
pub mod form_select;
pub mod multi_step;
pub mod password_input;
pub mod text_inputs;

#[cfg(test)]
mod tests;

use gpui_kit::{Hsla, InteractiveElement, Pixels, Styled, px};

use crate::gpui_app::pajamas::foundations::{BorderRadius, FocusRing};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k};

pub use self::choice_controls::{
    GlFormCheckbox, GlFormCheckboxGroup, GlFormCheckboxOption, GlFormRadio, GlFormRadioGroup,
    GlFormRadioOption,
};
pub use self::datepicker::{
    parse_iso_date, validate_date_range, DateConstraint, GlDatepicker, GlDaterangePicker,
    GlFormDate,
};
pub use self::form_combobox::GlFormCombobox;
pub use self::form_fields::{FieldValidator, FormFieldSpec, GlFormFields};
pub use self::form_group::{GlFormGroup, GlFormGroupLayout, GlFormInputGroup, GlInputGroupText};
pub use self::form_select::{GlFormSelect, GlSelectGroup, GlSelectOption};
pub use self::multi_step::{GlMultiStepFormTemplate, GlMultiStepItem};
pub use self::password_input::GlFormPasswordInput;
pub use self::text_inputs::{
    format_character_count, GlFormCharacterCount, GlFormInput, GlFormTextarea,
};

/// Standard Pajamas form input width presets (`Xs 80px` .. `Xl 560px` | `Full`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FormInputWidth { Xs, Sm, Md, Lg, Xl, #[default] Full }

impl FormInputWidth {
    pub fn fixed_px(self) -> Option<Pixels> {
        match self {
            Self::Xs => Some(px(80.0)),
            Self::Sm => Some(px(160.0)),
            Self::Md => Some(px(240.0)),
            Self::Lg => Some(px(320.0)),
            Self::Xl => Some(px(560.0)),
            Self::Full => None,
        }
    }

    /// Apply Pajamas responsive max-width (`w-full max-w-*` instead of rigid fixed width).
    pub fn apply_max_width<E: Styled>(self, el: E) -> E {
        match self.fixed_px() {
            Some(w) => el.w_full().max_w(w),
            None => el.w_full(),
        }
    }
}

/// Validation feedback state for Pajamas form controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ValidationState { #[default] Neutral, Valid, Invalid }

/// Resolved Pajamas `control.*` contextual tokens.
#[derive(Debug, Clone, Copy)]
pub struct FormControlColors {
    pub bg: Hsla,
    pub bg_disabled: Hsla,
    pub bg_readonly: Hsla,
    pub bg_concatenation: Hsla,
    pub bg_selected: Hsla,
    pub bg_selected_hover: Hsla,
    pub bg_selected_focus: Hsla,
    pub bg_selected_disabled: Hsla,
    pub border: Hsla,
    pub border_hover: Hsla,
    pub border_focus: Hsla,
    pub border_disabled: Hsla,
    pub border_error: Hsla,
    pub border_selected: Hsla,
    pub border_selected_hover: Hsla,
    pub border_selected_disabled: Hsla,
    pub placeholder: Hsla,
    pub indicator: Hsla,
    pub indicator_disabled: Hsla,
    pub danger_text: Hsla,
    pub success_text: Hsla,
}

impl FormControlColors {
    pub fn resolve(dark: bool) -> Self {
        let tk = |key: &str| require_token_color(key, dark);
        Self {
            bg: tk(k::CONTROL_BACKGROUND_COLOR_DEFAULT),
            bg_disabled: tk(k::CONTROL_BACKGROUND_COLOR_DISABLED),
            bg_readonly: tk(k::CONTROL_BACKGROUND_COLOR_READONLY),
            bg_concatenation: tk(k::CONTROL_BACKGROUND_COLOR_CONCATENATION),
            bg_selected: tk(k::CONTROL_BACKGROUND_COLOR_SELECTED_DEFAULT),
            bg_selected_hover: tk(k::CONTROL_BACKGROUND_COLOR_SELECTED_HOVER),
            bg_selected_focus: tk(k::CONTROL_BACKGROUND_COLOR_SELECTED_FOCUS),
            bg_selected_disabled: tk(k::CONTROL_BACKGROUND_COLOR_SELECTED_DISABLED),
            border: tk(k::CONTROL_BORDER_COLOR_DEFAULT),
            border_hover: tk(k::CONTROL_BORDER_COLOR_HOVER),
            border_focus: tk(k::CONTROL_BORDER_COLOR_FOCUS),
            border_disabled: tk(k::CONTROL_BORDER_COLOR_DISABLED),
            border_error: tk(k::CONTROL_BORDER_COLOR_ERROR),
            border_selected: tk(k::CONTROL_BORDER_COLOR_SELECTED_DEFAULT),
            border_selected_hover: tk(k::CONTROL_BORDER_COLOR_SELECTED_HOVER),
            border_selected_disabled: tk(k::CONTROL_BORDER_COLOR_SELECTED_DISABLED),
            placeholder: tk(k::CONTROL_PLACEHOLDER_COLOR),
            indicator: tk(k::CONTROL_INDICATOR_COLOR_SELECTED),
            indicator_disabled: tk(k::CONTROL_INDICATOR_COLOR_DISABLED),
            danger_text: tk(k::CONTROL_TEXT_COLOR_ERROR),
            success_text: tk(k::CONTROL_TEXT_COLOR_VALID),
        }
    }

    /// Pajamas keeps default border on `Valid` (no green border); only `Invalid` turns red.
    pub fn border_for(self, validation: ValidationState) -> Hsla {
        match validation {
            ValidationState::Invalid => self.border_error,
            ValidationState::Neutral | ValidationState::Valid => self.border,
        }
    }

    pub fn border_for_state(self, validation: ValidationState, disabled: bool, focused: bool) -> Hsla {
        if disabled {
            self.border_disabled
        } else if validation == ValidationState::Invalid {
            self.border_error
        } else if focused {
            self.border_focus
        } else {
            self.border
        }
    }
}

/// Options for [`apply_control_frame`], avoiding positional boolean flags across form & search inputs.
#[derive(Clone, Copy, Default)]
pub(crate) struct ControlFrameOpts {
    pub dark: bool,
    pub validation: ValidationState,
    pub disabled: bool,
    pub readonly: bool,
    pub focused: bool,
    pub borderless: bool,
}

/// Apply shared Pajamas control box styling (`8px` radius, state bg/border, hover, `FocusRing`).
pub(crate) fn apply_control_frame<E: Styled + InteractiveElement>(
    el: E,
    c: FormControlColors,
    opts: ControlFrameOpts,
) -> E {
    let bg = if opts.disabled {
        c.bg_disabled
    } else if opts.readonly {
        c.bg_readonly
    } else {
        c.bg
    };
    let mut styled = el.bg(bg);
    if !opts.borderless {
        styled = styled.rounded(BorderRadius::Lg.px());
    }
    if opts.readonly || opts.borderless {
        styled = styled.border_0();
    } else {
        let border = c.border_for_state(opts.validation, opts.disabled, opts.focused);
        styled = styled.border_1().border_color(border);
        if !opts.disabled && !opts.focused && opts.validation != ValidationState::Invalid {
            let hover = c.border_hover;
            styled = styled.hover(move |s| s.border_color(hover));
        }
    }
    if opts.focused && !opts.disabled && !opts.readonly && !opts.borderless {
        styled = styled.shadow(FocusRing::shadows(opts.dark));
    }
    styled
}
