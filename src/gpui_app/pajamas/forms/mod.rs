//! Pajamas Form Elements (16/16 complete with Token/Search/Filter) & Multi-Step Form Template.

pub mod choice_controls;
pub mod datepicker;
pub mod form_fields;
pub mod form_group;
pub mod multi_step;
pub mod select_combobox;
pub mod text_inputs;

#[cfg(test)]
mod tests;

use gpui_kit::{Hsla, Pixels, px};

use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k};

pub use self::choice_controls::{
    GlFormCheckbox, GlFormCheckboxGroup, GlFormCheckboxOption, GlFormRadio, GlFormRadioGroup,
    GlFormRadioOption,
};
pub use self::datepicker::{
    parse_iso_date, validate_date_range, DateConstraint, GlDatepicker, GlDaterangePicker,
    GlFormDate,
};
pub use self::form_fields::{FieldValidator, FormFieldSpec, GlFormFields};
pub use self::form_group::{GlFormGroup, GlFormGroupLayout, GlFormInputGroup, GlInputGroupText};
pub use self::multi_step::{GlMultiStepFormTemplate, GlMultiStepItem};
pub use self::select_combobox::{GlFormCombobox, GlFormSelect, GlSelectOption};
pub use self::text_inputs::{
    format_character_count, GlFormCharacterCount, GlFormInput, GlFormPasswordInput, GlFormTextarea,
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
}

/// Validation feedback state for Pajamas form controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ValidationState { #[default] Neutral, Valid, Invalid }

/// Resolved Pajamas `control.*` & `feedback.*` contextual tokens.
#[derive(Debug, Clone, Copy)]
pub struct FormControlColors {
    pub bg: Hsla,
    pub bg_disabled: Hsla,
    pub bg_readonly: Hsla,
    pub border: Hsla,
    pub border_error: Hsla,
    pub border_valid: Hsla,
    pub indicator: Hsla,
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
            border: tk(k::CONTROL_BORDER_COLOR_DEFAULT),
            border_error: tk(k::CONTROL_BORDER_COLOR_ERROR),
            border_valid: tk(k::STATUS_SUCCESS_ICON_COLOR),
            indicator: tk(k::CONTROL_INDICATOR_COLOR_SELECTED),
            danger_text: tk(k::FEEDBACK_DANGER_TEXT_COLOR),
            success_text: tk(k::FEEDBACK_SUCCESS_TEXT_COLOR),
        }
    }

    pub fn border_for(self, validation: ValidationState) -> Hsla {
        match validation {
            ValidationState::Neutral => self.border,
            ValidationState::Valid => self.border_valid,
            ValidationState::Invalid => self.border_error,
        }
    }
}
