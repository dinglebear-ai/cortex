use jiff::{SignedDuration, Timestamp, civil::DateTime, tz::Offset};

use super::{ServiceError, ServiceResult};

/// Format a UTC instant in the same `Z`-suffixed shape SQLite stores in
/// `received_at` (and that OTLP ingest writes for `timestamp`), so
/// lexicographic TEXT comparisons line up at boundary instants. The
/// `+00:00` form sorts strictly less than
/// `Z` character-by-character and can silently drop equal-instant rows from
/// boundary windows.
pub(crate) fn rfc3339_z(dt: Timestamp) -> String {
    format!("{dt:.3}")
}

/// Normalize a user-supplied time value to an RFC3339 string.
///
/// Accepts relative durations (`1h`, `30m`, `2d`, `90s`), the keywords
/// `now`/`today`/`yesterday`, and absolute timestamps (RFC3339, `YYYY-MM-DD`,
/// `YYYY-MM-DD HH:MM`). `now` is injected for deterministic testing — never
/// read the clock inside this function.
///
/// This is the single source of truth for time-value normalization across every
/// entry point. The CLI calls it during argument parsing; the service layer
/// calls it inside [`parse_required_timestamp`], so MCP and REST callers get the
/// same relative-time support the CLI has (an RFC3339 input passes through
/// unchanged — normalization is idempotent).
pub fn parse_time_arg(input: &str, now: Timestamp) -> ServiceResult<String> {
    let s = input.trim();
    if s.is_empty() {
        return Err(ServiceError::InvalidInput("empty time value".into()));
    }
    let dt = match s.to_ascii_lowercase().as_str() {
        "now" => now,
        "today" => start_of_day(now, 0),
        "yesterday" => start_of_day(now, 1),
        _ => {
            if let Some(dt) = parse_relative(s, now)? {
                dt
            } else if let Ok(dt) = s.parse::<Timestamp>() {
                dt
            } else {
                DateTime::strptime("%Y-%m-%d", s)
                    .or_else(|_| DateTime::strptime("%Y-%m-%d %H:%M", s))
                    .and_then(|dt| Offset::UTC.to_timestamp(dt))
                    .map_err(|_| ServiceError::InvalidInput(format!(
                        "unrecognized time value '{s}'; use e.g. 1h, 30m, 2d, yesterday, 2026-06-01, or an RFC3339 timestamp"
                    )))?
            }
        }
    };
    Ok(dt.display_with_offset(Offset::UTC).to_string())
}

/// Parse a relative duration (`<int><unit>`). Returns `Ok(None)` when `s` is not
/// a relative form so the caller can try absolute parsing; errors when the
/// numeric prefix parses but the unit is unknown or the value is negative.
fn parse_relative(s: &str, now: Timestamp) -> ServiceResult<Option<Timestamp>> {
    // `s` is non-empty (the caller guards empty input). Split on the final
    // *character* boundary, not the final byte, so a multibyte trailing char
    // (e.g. `5€`, `2д`) is rejected cleanly instead of panicking in `split_at`.
    let unit_char = s.chars().last().expect("caller guarantees non-empty input");
    let value = &s[..s.len() - unit_char.len_utf8()];
    if let Ok(n) = value.parse::<i64>() {
        if n < 0 {
            return Err(ServiceError::InvalidInput(
                "time value must not be negative; relative offsets are in the past (e.g. 2d)"
                    .into(),
            ));
        }
        let dur = match unit_char {
            's' => Some(SignedDuration::from_secs(n)),
            'm' => SignedDuration::try_from_mins(n),
            'h' => SignedDuration::try_from_hours(n),
            'd' => n.checked_mul(24).and_then(SignedDuration::try_from_hours),
            _ => {
                return Err(ServiceError::InvalidInput(format!(
                    "unknown time unit '{unit_char}'; use s, m, h, or d (e.g. 90s, 2d)"
                )));
            }
        };
        let out_of_range = || ServiceError::InvalidInput("relative time is out of range".into());
        let dur = dur.ok_or_else(out_of_range)?;
        return now.checked_sub(dur).map(Some).map_err(|_| out_of_range());
    }
    Ok(None)
}

/// Midnight UTC, `days_ago` days before `now`.
fn start_of_day(now: Timestamp, days_ago: i64) -> Timestamp {
    let date = Offset::UTC
        .to_datetime(now - SignedDuration::from_hours(24 * days_ago))
        .date();
    Offset::UTC
        .to_timestamp(date.at(0, 0, 0, 0))
        .expect("UTC midnight")
}

pub fn parse_optional_timestamp(
    raw: Option<&str>,
    field_name: &str,
) -> ServiceResult<Option<String>> {
    raw.map(|s| parse_required_timestamp(s, field_name).map(rfc3339_z))
        .transpose()
}

pub(super) fn parse_required_timestamp(raw: &str, field_name: &str) -> ServiceResult<Timestamp> {
    // Normalize relative/keyword/date forms (`1h`, `30m`, `yesterday`,
    // `2026-06-01`) to RFC3339 first so MCP/REST callers get the same support
    // the CLI already has; an RFC3339 input is passed through unchanged.
    let normalized = parse_time_arg(raw, Timestamp::now())
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid {field_name} '{raw}': {e}")))?;
    normalized.parse()
        .map_err(|e| {
            ServiceError::InvalidInput(format!(
                "Invalid {field_name} '{normalized}': {e}. Expected ISO 8601 / RFC3339 format, e.g. '2025-01-15T00:00:00Z'",
            ))
        })
}

#[cfg(test)]
#[path = "time_tests.rs"]
mod tests;
