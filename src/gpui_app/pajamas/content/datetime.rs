//! Pajamas Date and Time formatters (`design.gitlab.com/content/date-and-time`)
//! implemented with pure civil calendar arithmetic (zero extra crates).

/// Broken-down UTC calendar date and time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UtcDateTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

const MONTH_ABBR: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Convert Unix epoch seconds to [`UtcDateTime`] using Hinnant's Euclidean civil algorithm.
pub const fn unix_secs_to_utc(secs: i64) -> UtcDateTime {
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400) as u32;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = (yoe as i64 + era * 400) as i32;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    if m <= 2 { y += 1; }
    UtcDateTime {
        year: y,
        month: m,
        day: d,
        hour: (sod / 3_600) as u8,
        minute: ((sod % 3_600) / 60) as u8,
        second: (sod % 60) as u8,
    }
}

fn format_12h(hour: u8, minute: u8) -> String {
    let suffix = if hour < 12 { "am" } else { "pm" };
    let h12 = match hour % 12 { 0 => 12, h => h };
    format!("{h12}:{minute:02}{suffix}")
}

/// Pajamas absolute date (`Dec 3, 2026`).
pub fn format_absolute_date(secs: i64) -> String {
    let dt = unix_secs_to_utc(secs);
    let mon = MONTH_ABBR[(dt.month.clamp(1, 12) - 1) as usize];
    format!("{mon} {}, {}", dt.day, dt.year)
}

/// Pajamas absolute date and time (`Dec 3, 2026, 4:23pm`).
pub fn format_absolute_datetime(secs: i64) -> String {
    let dt = unix_secs_to_utc(secs);
    let mon = MONTH_ABBR[(dt.month.clamp(1, 12) - 1) as usize];
    format!("{mon} {}, {}, {}", dt.day, dt.year, format_12h(dt.hour, dt.minute))
}

/// Pajamas exact UTC tooltip string (`Dec 3, 2026 4:23pm UTC`).
pub fn format_tooltip_utc(secs: i64) -> String {
    let dt = unix_secs_to_utc(secs);
    let mon = MONTH_ABBR[(dt.month.clamp(1, 12) - 1) as usize];
    format!("{mon} {}, {} {} UTC", dt.day, dt.year, format_12h(dt.hour, dt.minute))
}

/// Canonical ISO-8601 UTC timestamp (`2026-12-03T16:23:00Z`).
pub fn format_iso8601_utc(secs: i64) -> String {
    let dt = unix_secs_to_utc(secs);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", dt.year, dt.month, dt.day, dt.hour, dt.minute, dt.second)
}

/// Pajamas relative timestamp (`Just now`, `5 minutes ago`, `2 hours ago`, `3 days ago`).
pub fn format_relative(timestamp_secs: i64, now_secs: i64) -> String {
    let delta = now_secs - timestamp_secs;
    let abs = delta.unsigned_abs();
    if abs < 45 { return "Just now".to_string(); }
    let unit = |n: u64, s: &str, p: &str| if n == 1 { format!("1 {s}") } else { format!("{n} {p}") };
    let body = if abs < 3_600 {
        unit((abs / 60).max(1), "minute", "minutes")
    } else if abs < 86_400 {
        unit(abs / 3_600, "hour", "hours")
    } else if abs < 7 * 86_400 {
        let days = abs / 86_400;
        if days == 1 && delta > 0 { return "yesterday".to_string(); }
        unit(days, "day", "days")
    } else if abs < 30 * 86_400 {
        unit(abs / (7 * 86_400), "week", "weeks")
    } else if abs < 365 * 86_400 {
        unit((abs / (30 * 86_400)).max(1), "month", "months")
    } else {
        unit(abs / (365 * 86_400), "year", "years")
    };
    if delta >= 0 { format!("{body} ago") } else { format!("in {body}") }
}

/// Relative timestamp within `cutoff_days`, switching to absolute date beyond threshold.
pub fn format_smart_timestamp(timestamp_secs: i64, now_secs: i64, cutoff_days: i64) -> String {
    let limit = cutoff_days.max(1) * 86_400;
    if (now_secs - timestamp_secs).abs() >= limit {
        format_absolute_date(timestamp_secs)
    } else {
        format_relative(timestamp_secs, now_secs)
    }
}

/// Pajamas job/pipeline duration formatter (`00:42`, `12m 34s`, `1h 04m 12s`).
pub fn format_duration(seconds: u64) -> String {
    let h = seconds / 3_600;
    let m = (seconds % 3_600) / 60;
    let s = seconds % 60;
    if h > 0 {
        format!("{h}h {m:02}m {s:02}s")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("00:{s:02}")
    }
}
