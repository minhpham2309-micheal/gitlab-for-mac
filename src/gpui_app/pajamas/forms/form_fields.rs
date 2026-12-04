//! Secret-safe, zero-regex declarative form controller (`GlFormFields`) & predicate validators.
//!
//! Fields marked `sensitive: true` redact their values as `"[REDACTED]"` in
//! `fmt::Debug`, never echo raw values in validation messages, and can be wiped
//! in one call via [`GlFormFields::clear_sensitive`].

use std::fmt;

use gpui_kit::SharedString;

/// Predicate-only validators (no regex crate dependency -> zero ReDoS risk).
#[derive(Clone, Copy)]
pub enum FieldValidator {
    Required(&'static str),
    MinLen(usize, &'static str),
    MaxLen(usize, &'static str),
    Predicate(fn(&str) -> bool, &'static str),
}

impl fmt::Debug for FieldValidator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Required(m) => f.debug_tuple("Required").field(m).finish(),
            Self::MinLen(n, m) => f.debug_tuple("MinLen").field(n).field(m).finish(),
            Self::MaxLen(n, m) => f.debug_tuple("MaxLen").field(n).field(m).finish(),
            Self::Predicate(_, m) => f.debug_tuple("Predicate").field(m).finish(),
        }
    }
}

impl FieldValidator {
    /// Validate `value` without ever interpolating raw secret input into the error string.
    pub fn check(self, value: &str) -> Result<(), &'static str> {
        match self {
            Self::Required(msg) => if value.trim().is_empty() { Err(msg) } else { Ok(()) },
            Self::MinLen(min, msg) => if value.chars().count() < min { Err(msg) } else { Ok(()) },
            Self::MaxLen(max, msg) => if value.chars().count() > max { Err(msg) } else { Ok(()) },
            Self::Predicate(pred, msg) => if pred(value) { Ok(()) } else { Err(msg) },
        }
    }
}

/// Declarative specification and live state for one field in [`GlFormFields`].
#[derive(Clone)]
pub struct FormFieldSpec {
    pub name: SharedString,
    value: String,
    pub sensitive: bool,
    pub dirty: bool,
    pub touched: bool,
    pub error: Option<SharedString>,
    pub validators: Vec<FieldValidator>,
}

impl fmt::Debug for FormFieldSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let display_val: &str = if self.sensitive { "[REDACTED]" } else { &self.value };
        f.debug_struct("FormFieldSpec")
            .field("name", &self.name)
            .field("value", &display_val)
            .field("sensitive", &self.sensitive)
            .field("dirty", &self.dirty)
            .field("touched", &self.touched)
            .field("error", &self.error)
            .finish()
    }
}

impl FormFieldSpec {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(), value: String::new(), sensitive: false,
            dirty: false, touched: false, error: None, validators: Vec::new(),
        }
    }
    pub fn initial_value(mut self, v: impl Into<String>) -> Self { self.value = v.into(); self }
    pub fn sensitive(mut self, s: bool) -> Self { self.sensitive = s; self }
    pub fn validator(mut self, v: FieldValidator) -> Self { self.validators.push(v); self }
    pub fn validators(mut self, vs: Vec<FieldValidator>) -> Self { self.validators = vs; self }
    pub fn value(&self) -> &str { &self.value }

    fn run_validators(&mut self) -> bool {
        for v in &self.validators {
            if let Err(msg) = v.check(&self.value) {
                self.error = Some(msg.into());
                return false;
            }
        }
        self.error = None;
        true
    }
}

/// Declarative form controller tracking dirty/touched/error state & redacting sensitive fields.
#[derive(Clone, Default)]
pub struct GlFormFields {
    fields: Vec<FormFieldSpec>,
}

impl fmt::Debug for GlFormFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GlFormFields").field("fields", &self.fields).finish()
    }
}

impl GlFormFields {
    pub fn new(fields: Vec<FormFieldSpec>) -> Self { Self { fields } }
    pub fn fields(&self) -> &[FormFieldSpec] { &self.fields }

    pub fn field(&self, name: &str) -> Option<&FormFieldSpec> {
        self.fields.iter().find(|f| f.name.as_ref() == name)
    }

    pub fn value(&self, name: &str) -> Option<&str> { self.field(name).map(FormFieldSpec::value) }
    pub fn error(&self, name: &str) -> Option<&SharedString> { self.field(name).and_then(|f| f.error.as_ref()) }

    pub fn set_value(&mut self, name: &str, value: impl Into<String>) -> bool {
        let Some(f) = self.fields.iter_mut().find(|f| f.name.as_ref() == name) else { return false; };
        f.value = value.into();
        f.dirty = true;
        if f.touched { let _ = f.run_validators(); }
        true
    }

    pub fn mark_touched(&mut self, name: &str) {
        if let Some(f) = self.fields.iter_mut().find(|f| f.name.as_ref() == name) {
            f.touched = true;
            let _ = f.run_validators();
        }
    }

    /// Validate all fields; returns `Err(first_invalid_field_name)` so caller can focus it.
    pub fn validate_all(&mut self) -> Result<(), SharedString> {
        let mut first_invalid: Option<SharedString> = None;
        for f in &mut self.fields {
            f.touched = true;
            if !f.run_validators() && first_invalid.is_none() {
                first_invalid = Some(f.name.clone());
            }
        }
        match first_invalid { Some(name) => Err(name), None => Ok(()) }
    }

    pub fn is_valid(&self) -> bool { self.fields.iter().all(|f| f.error.is_none()) }
    pub fn is_dirty(&self) -> bool { self.fields.iter().any(|f| f.dirty) }

    /// Wipe all fields marked `sensitive: true` (e.g., on successful submit or `HostChanged`).
    pub fn clear_sensitive(&mut self) {
        for f in &mut self.fields {
            if f.sensitive {
                f.value.clear();
                f.dirty = false;
                f.error = None;
            }
        }
    }
}
