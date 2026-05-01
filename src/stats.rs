use jiff::civil::Date;
use std::collections::HashMap;

use crate::config::Habit;
use crate::log;
use crate::{add_days, sub_days};

pub type State = HashMap<(String, Date), bool>;

#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub done: u32,
    pub of: u32,
}

impl Window {
    pub fn percent(&self) -> Option<f64> {
        if self.of == 0 {
            None
        } else {
            Some((self.done as f64 / self.of as f64) * 100.0)
        }
    }
}

#[derive(Debug, Clone)]
pub struct HabitStats {
    pub current_streak: u32,
    pub longest_streak: u32,
    pub last_7: Window,
    pub last_30: Window,
    pub all_time: Window,
    pub started: Date,
    pub days_since_start: u32,
    pub total_marks: u32,
}

pub fn compute(habit: &Habit, state: &State, today: Date) -> HabitStats {
    let total_days = day_offset(habit.created, today).max(0) as u32 + 1;
    let current_streak = current_streak(state, &habit.name, today, habit.created);
    let longest_streak = longest_streak(state, &habit.name, habit.created, today);
    let last_7 = window(state, &habit.name, today, 7, habit.created);
    let last_30 = window(state, &habit.name, today, 30, habit.created);
    let all_time = window(state, &habit.name, today, total_days, habit.created);
    HabitStats {
        current_streak,
        longest_streak,
        last_7,
        last_30,
        all_time,
        started: habit.created,
        days_since_start: total_days,
        total_marks: all_time.done,
    }
}

/// Current streak: consecutive done days ending at `today`. If today is not yet
/// done, the streak is measured ending at yesterday (so the user isn't punished
/// for running `kutimoj` before they've checked in).
fn current_streak(state: &State, habit: &str, today: Date, created: Date) -> u32 {
    let mut day = today;
    if !log::is_done(state, habit, day) {
        if day <= created {
            return 0;
        }
        day = sub_days(day, 1);
    }
    let mut count = 0u32;
    while day >= created && log::is_done(state, habit, day) {
        count += 1;
        if day <= created {
            break;
        }
        day = sub_days(day, 1);
    }
    count
}

fn longest_streak(state: &State, habit: &str, from: Date, to: Date) -> u32 {
    let mut day = from;
    let mut best = 0u32;
    let mut run = 0u32;
    while day <= to {
        if log::is_done(state, habit, day) {
            run += 1;
            if run > best {
                best = run;
            }
        } else {
            run = 0;
        }
        if day == to {
            break;
        }
        day = add_days(day, 1);
    }
    best
}

fn window(state: &State, habit: &str, today: Date, n_days: u32, created: Date) -> Window {
    let total_days = day_offset(created, today).max(0) as u32 + 1;
    let n = n_days.min(total_days);
    let mut done = 0u32;
    for i in 0..n {
        let d = sub_days(today, i as i64);
        if log::is_done(state, habit, d) {
            done += 1;
        }
    }
    Window { done, of: n }
}

/// Days from `from` to `to`. Negative if `to` is before `from`.
pub fn day_offset(from: Date, to: Date) -> i64 {
    if from == to {
        return 0;
    }
    let forward = to > from;
    let (a, b) = if forward { (from, to) } else { (to, from) };
    let mut d = a;
    let mut count: i64 = 0;
    while d < b {
        d = add_days(d, 1);
        count += 1;
    }
    if forward { count } else { -count }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn habit(name: &str, created: Date) -> Habit {
        Habit {
            name: name.to_string(),
            created,
        }
    }

    fn state_with(entries: &[(&str, Date, bool)]) -> State {
        let mut s = State::new();
        for (h, d, v) in entries {
            s.insert((h.to_string(), *d), *v);
        }
        s
    }

    #[test]
    fn empty_streak_when_no_marks() {
        let h = habit("teeth", date(2026, 4, 1));
        let state = State::new();
        let s = compute(&h, &state, date(2026, 4, 30));
        assert_eq!(s.current_streak, 0);
        assert_eq!(s.longest_streak, 0);
        assert_eq!(s.all_time.done, 0);
        assert_eq!(s.all_time.of, 30);
    }

    #[test]
    fn sub_days_keeps_hash_consistent() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let a = date(2026, 4, 29);
        let b = crate::sub_days(date(2026, 4, 30), 1);
        let h = |d: Date| {
            let mut h = DefaultHasher::new();
            d.hash(&mut h);
            h.finish()
        };
        assert_eq!(a, b);
        assert_eq!(h(a), h(b));
    }

    #[test]
    fn streak_includes_today_when_done() {
        let h = habit("teeth", date(2026, 4, 1));
        let state = state_with(&[
            ("teeth", date(2026, 4, 28), true),
            ("teeth", date(2026, 4, 29), true),
            ("teeth", date(2026, 4, 30), true),
        ]);
        let s = compute(&h, &state, date(2026, 4, 30));
        assert_eq!(s.current_streak, 3);
    }

    #[test]
    fn streak_grace_when_today_not_done() {
        let h = habit("teeth", date(2026, 4, 1));
        let state = state_with(&[
            ("teeth", date(2026, 4, 28), true),
            ("teeth", date(2026, 4, 29), true),
        ]);
        let s = compute(&h, &state, date(2026, 4, 30));
        assert_eq!(s.current_streak, 2);
    }

    #[test]
    fn streak_breaks_after_two_misses() {
        let h = habit("teeth", date(2026, 4, 1));
        let state = state_with(&[("teeth", date(2026, 4, 28), true)]);
        // Today is Apr 30, yesterday Apr 29 not done, two days ago Apr 28 done.
        // Grace allows yesterday → not done, so streak is 0.
        let s = compute(&h, &state, date(2026, 4, 30));
        assert_eq!(s.current_streak, 0);
    }

    #[test]
    fn longest_streak_finds_max_run() {
        let h = habit("teeth", date(2026, 4, 1));
        let state = state_with(&[
            ("teeth", date(2026, 4, 1), true),
            ("teeth", date(2026, 4, 2), true),
            ("teeth", date(2026, 4, 3), true),
            // gap
            ("teeth", date(2026, 4, 5), true),
            ("teeth", date(2026, 4, 6), true),
        ]);
        let s = compute(&h, &state, date(2026, 4, 30));
        assert_eq!(s.longest_streak, 3);
    }

    #[test]
    fn windows_capped_to_habit_age() {
        // Habit created today; last_7 should be 1/1, not 1/7.
        let h = habit("teeth", date(2026, 4, 30));
        let state = state_with(&[("teeth", date(2026, 4, 30), true)]);
        let s = compute(&h, &state, date(2026, 4, 30));
        assert_eq!(s.last_7.done, 1);
        assert_eq!(s.last_7.of, 1);
        assert_eq!(s.last_30.done, 1);
        assert_eq!(s.last_30.of, 1);
    }

    #[test]
    fn day_offset_basic() {
        assert_eq!(day_offset(date(2026, 4, 1), date(2026, 4, 1)), 0);
        assert_eq!(day_offset(date(2026, 4, 1), date(2026, 4, 30)), 29);
        assert_eq!(day_offset(date(2026, 4, 30), date(2026, 4, 1)), -29);
    }
}
