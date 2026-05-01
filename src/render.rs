use anyhow::Result;
use jiff::civil::Date;
use owo_colors::OwoColorize;
use serde::Serialize;
use std::fmt::Write as _;

use crate::config::Habit;
use crate::log;
use crate::stats::{self, HabitStats, State};
use crate::sub_days;

/// Glyph for a "done" cell.
pub const DONE: &str = "■";
/// Glyph for a "missed" cell.
pub const MISSED: &str = "·";
/// Glyph for a cell predating the habit's creation.
pub const BLANK: &str = " ";

fn paint_done(s: &str, color: bool) -> String {
    if color { s.green().to_string() } else { s.to_string() }
}

fn paint_missed(s: &str, color: bool) -> String {
    if color {
        s.bright_black().to_string()
    } else {
        s.to_string()
    }
}

fn paint_dim(s: &str, color: bool) -> String {
    if color {
        s.bright_black().to_string()
    } else {
        s.to_string()
    }
}

/// Auto-fit weeks to terminal width when not explicitly specified.
pub fn auto_weeks(label_w: usize) -> usize {
    // overhead = label + 2 spaces + 3 spaces + streak suffix (~6)
    let overhead = label_w + 2 + 3 + 6;
    let cols = terminal_size::terminal_size()
        .map(|(w, _)| w.0 as usize)
        .unwrap_or(80);
    let usable = cols.saturating_sub(overhead);
    // each week = 7 cells + 1 separator = 8 chars; last week has no trailing separator
    // so weeks = (usable + 1) / 8, clamped
    let weeks = (usable + 1) / 8;
    weeks.clamp(4, 52)
}

pub fn heatmap(habits: &[Habit], state: &State, today: Date, weeks: usize, color: bool) -> String {
    if habits.is_empty() {
        return "no habits yet — add one with `kutimoj add <name>`\n".to_string();
    }
    let label_w = habits.iter().map(|h| h.name.len()).max().unwrap_or(0).max(8);
    let total_days = weeks * 7;
    let start = sub_days(today, total_days as i64 - 1);

    let mut out = String::new();

    // Header line: date range and "today →" anchor
    let header = format!(
        "{:<lw$}  {} → {}",
        "",
        start,
        today,
        lw = label_w
    );
    let _ = writeln!(out, "{}", paint_dim(&header, color));

    for habit in habits {
        let s = stats::compute(habit, state, today);
        let _ = write!(out, "{:<lw$}  ", habit.name, lw = label_w);
        for i in (0..total_days).rev() {
            let d = sub_days(today, i as i64);
            if d < habit.created {
                out.push_str(BLANK);
            } else if log::is_done(state, &habit.name, d) {
                out.push_str(&paint_done(DONE, color));
            } else {
                out.push_str(&paint_missed(MISSED, color));
            }
            if i > 0 && i % 7 == 0 {
                out.push(' ');
            }
        }
        let suffix = format!("   {}d", s.current_streak);
        out.push_str(&paint_dim(&suffix, color));
        out.push('\n');
    }
    out
}

pub fn stats_summary(habits: &[Habit], state: &State, today: Date, _color: bool) -> String {
    if habits.is_empty() {
        return "no habits yet — add one with `kutimoj add <name>`\n".to_string();
    }
    let label_w = habits.iter().map(|h| h.name.len()).max().unwrap_or(0).max(8);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:<lw$}  {:>8}  {:>6}  {:>5}  {:>7}  {:>13}",
        "",
        "current",
        "best",
        "7d",
        "30d",
        "all-time",
        lw = label_w
    );
    for h in habits {
        let s = stats::compute(h, state, today);
        let pct = s
            .all_time
            .percent()
            .map(|p| format!("({:>3.0}%)", p))
            .unwrap_or_default();
        let all_time_str = format!(
            "{}/{} {}",
            s.all_time.done, s.all_time.of, pct
        );
        let _ = writeln!(
            out,
            "{:<lw$}  {:>8}  {:>6}  {:>5}  {:>7}  {:>13}",
            h.name,
            format!("{}d", s.current_streak),
            format!("{}d", s.longest_streak),
            format!("{}/{}", s.last_7.done, s.last_7.of),
            format!("{}/{}", s.last_30.done, s.last_30.of),
            all_time_str,
            lw = label_w
        );
    }
    out
}

pub fn stats_detail(habit: &Habit, state: &State, today: Date) -> String {
    let s = stats::compute(habit, state, today);
    let mut out = String::new();
    let _ = writeln!(out, "{}", habit.name);
    let _ = writeln!(out, "  current streak    {} days", s.current_streak);
    let _ = writeln!(out, "  longest streak    {} days", s.longest_streak);
    let pct7 = s.last_7.percent().map(|p| format!("({:>3.0}%)", p)).unwrap_or_default();
    let pct30 = s.last_30.percent().map(|p| format!("({:>3.0}%)", p)).unwrap_or_default();
    let pctall = s.all_time.percent().map(|p| format!("({:>3.0}%)", p)).unwrap_or_default();
    let _ = writeln!(
        out,
        "  last 7 days       {}/{}  {}",
        s.last_7.done, s.last_7.of, pct7
    );
    let _ = writeln!(
        out,
        "  last 30 days      {}/{}  {}",
        s.last_30.done, s.last_30.of, pct30
    );
    let _ = writeln!(
        out,
        "  all time          {}/{}  {}",
        s.all_time.done, s.all_time.of, pctall
    );
    let _ = writeln!(
        out,
        "  started           {}  ({} days ago)",
        s.started,
        s.days_since_start.saturating_sub(1)
    );
    let _ = writeln!(out, "  total marks       {}", s.total_marks);
    out
}

#[derive(Serialize)]
struct HeatmapJson {
    today: Date,
    weeks: usize,
    habits: Vec<HabitJson>,
}

#[derive(Serialize)]
struct HabitJson {
    name: String,
    started: Date,
    current_streak: u32,
    days: Vec<DayJson>,
}

#[derive(Serialize)]
struct DayJson {
    date: Date,
    done: bool,
}

pub fn heatmap_json(habits: &[Habit], state: &State, today: Date, weeks: usize) -> Result<String> {
    let total_days = weeks * 7;
    let mut out = HeatmapJson {
        today,
        weeks,
        habits: Vec::new(),
    };
    for h in habits {
        let s = stats::compute(h, state, today);
        let mut days = Vec::new();
        for i in (0..total_days).rev() {
            let d = sub_days(today, i as i64);
            if d < h.created {
                continue;
            }
            days.push(DayJson {
                date: d,
                done: log::is_done(state, &h.name, d),
            });
        }
        out.habits.push(HabitJson {
            name: h.name.clone(),
            started: h.created,
            current_streak: s.current_streak,
            days,
        });
    }
    Ok(serde_json::to_string_pretty(&out)?)
}

#[derive(Serialize)]
struct StatsJson {
    name: String,
    started: Date,
    current_streak: u32,
    best_streak: u32,
    last_7: WindowJson,
    last_30: WindowJson,
    all_time: WindowJson,
    total_marks: u32,
    days_since_start: u32,
}

#[derive(Serialize)]
struct WindowJson {
    done: u32,
    of: u32,
}

impl From<&HabitStats> for StatsJson {
    fn from(s: &HabitStats) -> Self {
        StatsJson {
            name: String::new(),
            started: s.started,
            current_streak: s.current_streak,
            best_streak: s.longest_streak,
            last_7: WindowJson {
                done: s.last_7.done,
                of: s.last_7.of,
            },
            last_30: WindowJson {
                done: s.last_30.done,
                of: s.last_30.of,
            },
            all_time: WindowJson {
                done: s.all_time.done,
                of: s.all_time.of,
            },
            total_marks: s.total_marks,
            days_since_start: s.days_since_start,
        }
    }
}

pub fn stats_json(habits: &[Habit], state: &State, today: Date) -> Result<String> {
    let entries: Vec<StatsJson> = habits
        .iter()
        .map(|h| {
            let mut j: StatsJson = (&stats::compute(h, state, today)).into();
            j.name = h.name.clone();
            j
        })
        .collect();
    Ok(serde_json::to_string_pretty(&entries)?)
}

pub fn list_json(habits: &[Habit]) -> Result<String> {
    Ok(serde_json::to_string_pretty(habits)?)
}
