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

use crate::gpui_app::pajamas::tokens::{token_color, PajamasTokens};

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
        let t = PajamasTokens::for_mode(dark);
        let tk = |k: &str, fb: Hsla| token_color(k, dark).unwrap_or(fb);
        Self {
            bg: tk("control.background.color.default", t.bg_default.hsla()),
            bg_disabled: tk("control.background.color.disabled", t.bg_disabled.hsla()),
            bg_readonly: tk("control.background.color.readonly", t.bg_subtle.hsla()),
            border: tk("control.border.color.default", t.control_border.hsla()),
            border_error: tk("control.border.color.error", t.control_border_error.hsla()),
            border_valid: tk("status.success.icon.color", t.status_success_icon.hsla()),
            indicator: tk("control.indicator.color.selected", t.btn_confirm_bg.hsla()),
            danger_text: tk("feedback.danger.text.color", t.text_danger.hsla()),
            success_text: tk("feedback.success.text.color", t.text_success.hsla()),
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
