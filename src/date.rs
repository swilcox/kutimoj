use anyhow::{Result, bail};
use jiff::civil::{Date, Weekday};

use crate::try_sub_days;

/// Parse a user-facing date specifier into a civil date, given today's date.
///
/// Accepted forms:
/// - "today", "yesterday"
/// - "Nd" — N days ago (e.g. "2d")
/// - weekday names: "mon", "tue", ..., "sun" (full or 3-letter), most recent past occurrence
/// - ISO date: "YYYY-MM-DD"
pub fn parse_when(input: &str, today: Date) -> Result<Date> {
    let s = input.trim().to_lowercase();
    if s.is_empty() || s == "today" {
        return Ok(today);
    }
    if s == "yesterday" {
        return try_sub_days(today, 1);
    }

    if let Some(day) = parse_weekday(&s) {
        return Ok(most_recent_weekday(today, day));
    }

    // "Nd" form
    if let Some(stripped) = s.strip_suffix('d') {
        if let Ok(n) = stripped.parse::<i64>() {
            if n < 0 {
                bail!("negative day offset: {input}");
            }
            return try_sub_days(today, n);
        }
    }

    // ISO date
    if let Ok(d) = s.parse::<Date>() {
        if d > today {
            bail!("date is in the future: {input}");
        }
        return Ok(d);
    }

    bail!("could not parse date: {input}")
}

fn parse_weekday(s: &str) -> Option<Weekday> {
    Some(match s {
        "mon" | "monday" => Weekday::Monday,
        "tue" | "tues" | "tuesday" => Weekday::Tuesday,
        "wed" | "wednesday" => Weekday::Wednesday,
        "thu" | "thur" | "thurs" | "thursday" => Weekday::Thursday,
        "fri" | "friday" => Weekday::Friday,
        "sat" | "saturday" => Weekday::Saturday,
        "sun" | "sunday" => Weekday::Sunday,
        _ => return None,
    })
}

/// Most recent occurrence of `target` weekday at or before `today`.
/// If `today` is already that weekday, returns today.
fn most_recent_weekday(today: Date, target: Weekday) -> Date {
    let today_n = today.weekday().to_monday_zero_offset() as i64;
    let target_n = target.to_monday_zero_offset() as i64;
    let mut delta = today_n - target_n;
    if delta < 0 {
        delta += 7;
    }
    crate::sub_days(today, delta)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn today() -> Date {
        // 2026-04-30 is a Thursday
        date(2026, 4, 30)
    }

    #[test]
    fn today_and_aliases() {
        assert_eq!(parse_when("today", today()).unwrap(), today());
        assert_eq!(parse_when("", today()).unwrap(), today());
        assert_eq!(parse_when("TODAY", today()).unwrap(), today());
    }

    #[test]
    fn yesterday() {
        assert_eq!(parse_when("yesterday", today()).unwrap(), date(2026, 4, 29));
    }

    #[test]
    fn n_days_ago() {
        assert_eq!(parse_when("0d", today()).unwrap(), today());
        assert_eq!(parse_when("1d", today()).unwrap(), date(2026, 4, 29));
        assert_eq!(parse_when("7d", today()).unwrap(), date(2026, 4, 23));
        assert_eq!(parse_when("30d", today()).unwrap(), date(2026, 3, 31));
    }

    #[test]
    fn weekday_returns_today_if_match() {
        // 2026-04-30 is Thursday
        assert_eq!(parse_when("thu", today()).unwrap(), today());
        assert_eq!(parse_when("thursday", today()).unwrap(), today());
    }

    #[test]
    fn weekday_goes_back_to_most_recent() {
        // From Thursday: Wed = 1d ago, Tue = 2d ago, ..., Fri = 6d ago
        assert_eq!(parse_when("wed", today()).unwrap(), date(2026, 4, 29));
        assert_eq!(parse_when("mon", today()).unwrap(), date(2026, 4, 27));
        assert_eq!(parse_when("fri", today()).unwrap(), date(2026, 4, 24));
    }

    #[test]
    fn iso_date() {
        assert_eq!(parse_when("2026-04-15", today()).unwrap(), date(2026, 4, 15));
    }

    #[test]
    fn rejects_future_iso() {
        assert!(parse_when("2026-05-01", today()).is_err());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_when("nope", today()).is_err());
        assert!(parse_when("-1d", today()).is_err());
    }
}
