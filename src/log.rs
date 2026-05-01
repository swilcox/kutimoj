use anyhow::{Context, Result};
use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};

use crate::config;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub habit: String,
    pub date: Date,
    pub done: bool,
    pub ts: Timestamp,
}

pub fn append(habit: &str, date: Date, done: bool) -> Result<()> {
    config::ensure_dir()?;
    let path = config::log_path()?;
    let event = Event {
        habit: habit.to_string(),
        date,
        done,
        ts: Timestamp::now(),
    };
    let line = serde_json::to_string(&event).context("serializing event")?;
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    writeln!(f, "{line}")?;
    f.sync_all()?;
    Ok(())
}

pub fn read_events() -> Result<Vec<Event>> {
    let path = config::log_path()?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let f = fs::File::open(&path).with_context(|| format!("opening {}", path.display()))?;
    let reader = BufReader::new(f);
    let mut events = Vec::new();
    for (i, line) in reader.lines().enumerate() {
        let line = line.with_context(|| format!("reading {} line {}", path.display(), i + 1))?;
        if line.trim().is_empty() {
            continue;
        }
        let event: Event = serde_json::from_str(&line)
            .with_context(|| format!("parsing {} line {}", path.display(), i + 1))?;
        events.push(event);
    }
    Ok(events)
}

/// Replay events into a `(habit, date) -> done` map. Last write per key wins,
/// where "last" is determined by event timestamp.
pub fn load_state() -> Result<HashMap<(String, Date), bool>> {
    let mut events = read_events()?;
    events.sort_by_key(|e| e.ts);
    let mut state = HashMap::new();
    for e in events {
        state.insert((e.habit, e.date), e.done);
    }
    Ok(state)
}

/// Returns true if a habit is marked done on a given date.
pub fn is_done(state: &HashMap<(String, Date), bool>, habit: &str, date: Date) -> bool {
    state
        .get(&(habit.to_string(), date))
        .copied()
        .unwrap_or(false)
}
