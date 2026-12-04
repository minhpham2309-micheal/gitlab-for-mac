//! Unit tests for Phase 7 forms: validation, sensitive `Debug` redaction, character count, dates.

use super::{
    format_character_count, parse_iso_date, validate_date_range, DateConstraint, FieldValidator,
    FormControlColors, FormFieldSpec, FormInputWidth, GlFormFields,
};

#[test]
fn form_fields_predicate_validation_sensitive_debug_redaction_and_clear() {
    let mut fields = GlFormFields::new(vec![
        FormFieldSpec::new("host")
            .validator(FieldValidator::Required("Host is required"))
            .validator(FieldValidator::Predicate(|v| v.contains('.'), "Enter a valid hostname")),
        FormFieldSpec::new("token")
            .sensitive(true)
            .validator(FieldValidator::Required("Token is required"))
            .validator(FieldValidator::MinLen(8, "Token must be at least 8 characters")),
    ]);

    assert_eq!(fields.validate_all().unwrap_err().as_ref(), "host");
    assert!(!fields.is_valid());

    fields.set_value("host", "gitlab.example.com");
    let secret = "aaaaaaaaaaaa";
    fields.set_value("token", secret);
    assert!(fields.validate_all().is_ok());

    // Debug representation MUST redact sensitive fields and NEVER leak the secret.
    let dbg = format!("{fields:?}");
    assert!(dbg.contains("[REDACTED]"));
    assert!(!dbg.contains(secret));

    // Error messages on sensitive fields MUST NEVER echo raw values.
    fields.set_value("token", "short");
    assert_eq!(fields.validate_all().unwrap_err().as_ref(), "token");
    let err = fields.error("token").unwrap().as_ref();
    assert!(!err.contains("short"));

    fields.clear_sensitive();
    assert_eq!(fields.value("token"), Some(""));
    assert_eq!(fields.value("host"), Some("gitlab.example.com"));
}

#[test]
fn character_count_and_date_range_constraints_work() {
    assert_eq!(format_character_count(9, 10), ("1 character remaining".into(), false));
    assert_eq!(format_character_count(10, 10), ("0 characters remaining".into(), false));
    assert_eq!(format_character_count(13, 10), ("3 characters over limit".into(), true));

    let s = parse_iso_date("2026-02-28").unwrap();
    let e = parse_iso_date("2026-03-05").unwrap();
    assert!(parse_iso_date("2026-02-29").is_none()); // 2026 is not a leap year
    assert!(parse_iso_date("2024-02-29").is_some()); // 2024 is a leap year

    let c = DateConstraint { min_date: Some((2026, 1, 1)), max_date: Some((2026, 12, 31)), max_range_days: Some(30) };
    assert_eq!(validate_date_range(s, e, &c), Ok(5));
    assert!(validate_date_range(e, s, &c).is_err());
    assert!(validate_date_range(s, (2026, 5, 1), &c).is_err());

    assert!(FormInputWidth::Xs.fixed_px().is_some());
    assert!(FormInputWidth::Full.fixed_px().is_none());
    assert_ne!(FormControlColors::resolve(false).bg, FormControlColors::resolve(true).bg);
}
