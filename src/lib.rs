pub mod cli;
pub mod config;
pub mod date;
pub mod log;
pub mod render;
pub mod stats;

use jiff::Span;
use jiff::civil::Date;

/// Resolves "today" — pinned by `KUTIMOJ_TODAY` (ISO date) for tests, otherwise system date.
pub fn today() -> anyhow::Result<Date> {
    if let Ok(s) = std::env::var("KUTIMOJ_TODAY") {
        return s.parse::<Date>().map_err(|e| anyhow::anyhow!("KUTIMOJ_TODAY: {e}"));
    }
    let zoned = jiff::Zoned::now();
    Ok(zoned.date())
}

/// Subtract `n` days from a date and rebuild via `Date::new` to ensure consistent hash.
///
/// jiff 0.1.29's `Date` violates the Eq/Hash invariant after arithmetic via `checked_sub`:
/// the resulting `Date` compares equal to a freshly-constructed one but hashes differently,
/// which silently breaks `HashMap` lookups. Rebuilding from year/month/day normalizes it.
pub fn sub_days(d: Date, n: i64) -> Date {
    let r = d
        .checked_sub(Span::new().days(n))
        .expect("date arithmetic underflow");
    Date::new(r.year(), r.month(), r.day()).expect("date normalization")
}

pub fn add_days(d: Date, n: i64) -> Date {
    let r = d
        .checked_add(Span::new().days(n))
        .expect("date arithmetic overflow");
    Date::new(r.year(), r.month(), r.day()).expect("date normalization")
}

/// Try variants returning `Result` for cases where overflow is plausible (user input).
pub fn try_sub_days(d: Date, n: i64) -> anyhow::Result<Date> {
    let r = d
        .checked_sub(Span::new().days(n))
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    Date::new(r.year(), r.month(), r.day()).map_err(|e| anyhow::anyhow!("{e}"))
}
