//! Calendar dates without a dependency: validation and today's date in UTC.

use std::time::{SystemTime, UNIX_EPOCH};

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// True when `value` is a real calendar date written `YYYY-MM-DD`.
pub fn is_valid(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return false;
    };
    if (year.len(), month.len(), day.len()) != (4, 2, 2) {
        return false;
    }
    let num = |s: &str| s.parse::<u32>().ok();
    match (num(year), num(month), num(day)) {
        (Some(y), Some(m), Some(d)) => (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m),
        _ => false,
    }
}

/// Civil date of a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `YYYY-MM-DD` for a day count since the Unix epoch.
pub fn format_days(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Day count since 1970-01-01 of a civil date (inverse of [`civil_from_days`]).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Seconds since the Unix epoch of an RFC 3339 UTC timestamp written
/// `YYYY-MM-DDTHH:MM:SS[.fraction]Z` (the form GitHub uses); `None` otherwise.
pub fn parse_rfc3339(value: &str) -> Option<i64> {
    let body = value.strip_suffix('Z')?;
    let (date, time) = body.split_once('T')?;
    let time = time.split_once('.').map_or(time, |(whole, frac)| {
        if frac.bytes().all(|b| b.is_ascii_digit()) && !frac.is_empty() {
            whole
        } else {
            ""
        }
    });
    if !is_valid(date) {
        return None;
    }
    let parts: Vec<&str> = time.split(':').collect();
    let [hour, minute, second] = parts.as_slice() else {
        return None;
    };
    let field = |s: &str, max: i64| {
        let ok = s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
        s.parse::<i64>().ok().filter(|n| ok && *n <= max)
    };
    let (h, m, s) = (field(hour, 23)?, field(minute, 59)?, field(second, 59)?);
    let num = |part: &str| part.parse::<i64>().ok();
    let ymd: Vec<&str> = date.split('-').collect();
    let [year, month, day] = ymd.as_slice() else {
        return None;
    };
    let days = days_from_civil(num(year)?, num(month)?, num(day)?);
    Some(days * 86_400 + h * 3600 + m * 60 + s)
}

/// `YYYY-MM-DD HH:MM` (UTC) for seconds since the Unix epoch.
pub fn format_datetime(secs: i64) -> String {
    let rem = secs.rem_euclid(86_400);
    format!(
        "{} {:02}:{:02}",
        format_days(secs.div_euclid(86_400)),
        rem / 3600,
        rem % 3600 / 60
    )
}

/// Today's date in UTC (the epoch date if the clock is before 1970).
pub fn today_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format_days(i64::try_from(secs / 86_400).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: internal — date helper behind the SPEC-0002/AC-5 header check
    #[test]
    fn validates_calendar_dates() {
        assert!(is_valid("2026-12-22"));
        assert!(is_valid("2028-02-29"));
        for bad in [
            "2026-02-29",
            "2026-13-01",
            "2026-1-01",
            "YYYY-MM-DD",
            "",
            "2026-12-32",
        ] {
            assert!(!is_valid(bad), "{bad}");
        }
    }

    // verifies: internal — date helper behind `kailos-spec new` (SPEC-0002/AC-10)
    #[test]
    fn formats_epoch_days() {
        assert_eq!(format_days(0), "1970-01-01");
        assert_eq!(format_days(19_723), "2024-01-01");
        assert_eq!(format_days(20_809), "2026-12-22");
    }

    // verifies: internal — timestamp helper behind `kailos-spec metrics` (SPEC-0002/AC-13)
    #[test]
    fn parses_and_formats_rfc3339() {
        assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some(0));
        let secs = parse_rfc3339("2026-12-22T09:33:45Z");
        assert_eq!(secs, Some(20_809 * 86_400 + 9 * 3600 + 33 * 60 + 45));
        assert_eq!(parse_rfc3339("2026-12-22T09:33:45.250Z"), secs);
        assert_eq!(format_datetime(secs.unwrap_or(0)), "2026-12-22 09:33");
        for bad in [
            "2026-12-22T09:33:45",
            "2026-12-22 09:33:45Z",
            "2026-13-22T09:33:45Z",
            "2026-12-22T24:00:00Z",
            "2026-12-22T09:33:45.Z",
            "x",
        ] {
            assert_eq!(parse_rfc3339(bad), None, "{bad}");
        }
    }
}
