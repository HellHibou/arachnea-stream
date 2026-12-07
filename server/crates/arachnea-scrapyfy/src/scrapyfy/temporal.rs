//! Checked UTC interval and fixed-duration arithmetic.

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};

/// Validates a half-open interval of at most seven days.
///
/// # Arguments
/// * `start` - Inclusive Unix-second boundary.
/// * `end` - Exclusive Unix-second boundary.
///
/// # Errors
/// Rejects reversed, empty, excessive or out-of-calendar windows.
pub fn validate_window(start: i64, end: i64) -> Result<()> {
    let span = end
        .checked_sub(start)
        .context("window arithmetic overflow")?;
    if !(1..=crate::QUERY_WINDOW_MAX_SECONDS).contains(&span) {
        bail!(
            "window must satisfy start < end and span <= {} seconds",
            crate::QUERY_WINDOW_MAX_SECONDS
        );
    }
    DateTime::<Utc>::from_timestamp(start, 0).context("start outside supported calendar range")?;
    DateTime::<Utc>::from_timestamp(end, 0).context("end outside supported calendar range")?;
    Ok(())
}

/// Resolves the UTC calendar day containing the supplied instant.
///
/// # Arguments
/// * `now` - Reference instant in Unix seconds, independent of the host timezone.
///
/// # Returns
/// Inclusive and exclusive midnight boundaries in UTC seconds.
///
/// # Errors
/// Rejects calendar-range and arithmetic overflows.
pub fn utc_day_window(now: i64) -> Result<(i64, i64)> {
    DateTime::<Utc>::from_timestamp(now, 0)
        .context("execution clock outside supported calendar range")?;
    let start = now
        .div_euclid(crate::QUERY_UTC_DAY_SECONDS)
        .checked_mul(crate::QUERY_UTC_DAY_SECONDS)
        .context("UTC midnight overflow")?;
    let end = start
        .checked_add(crate::QUERY_UTC_DAY_SECONDS)
        .context("UTC day end overflow")?;
    validate_window(start, end)?;
    Ok((start, end))
}

/// Parses a fixed ISO 8601 duration into an integral number of seconds.
///
/// Calendar months/years and fractional values are rejected rather than estimated.
///
/// # Arguments
/// * `value` - Duration containing optional days and time hours/minutes/seconds.
///
/// # Errors
/// Rejects unsupported, empty, malformed or overflowing durations.
pub fn duration_seconds(value: &str) -> Result<i64> {
    use std::sync::LazyLock;
    static PATTERN: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^P(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$").unwrap()
    });
    let captures = PATTERN
        .captures(value)
        .context("invalid fixed ISO 8601 duration")?;
    if !(1..=4).any(|index| captures.get(index).is_some()) || value.ends_with('T') {
        bail!("ISO 8601 duration requires a component");
    }
    [86_400i64, 3_600, 60, 1]
        .into_iter()
        .enumerate()
        .try_fold(0i64, |sum, (index, factor)| {
            let amount = captures
                .get(index + 1)
                .map(|v| v.as_str())
                .unwrap_or("0")
                .parse::<i64>()?;
            sum.checked_add(amount.checked_mul(factor).context("duration overflow")?)
                .context("duration overflow")
        })
}
