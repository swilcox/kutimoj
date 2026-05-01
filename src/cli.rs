use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use owo_colors::OwoColorize;
use std::io::{self, BufRead, BufReader, IsTerminal};

use crate::config::{self, Habit};
use crate::date;
use crate::log;
use crate::render;
use crate::stats;

#[derive(Parser)]
#[command(name = "kutimoj", version, about = "Track daily habits")]
struct Cli {
    /// Output JSON instead of formatted text (read commands only).
    #[arg(long, global = true)]
    json: bool,
    /// Disable color output.
    #[arg(long, global = true)]
    no_color: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Mark a habit done (today by default).
    Mark {
        name: String,
        when: Option<String>,
    },
    /// Unmark a habit.
    Undo {
        name: String,
        when: Option<String>,
    },
    /// Add a new habit.
    Add { name: String },
    /// Remove a habit. The event log is preserved.
    Rm { name: String },
    /// List active habits.
    List,
    /// Show the heatmap.
    Show {
        /// Number of weeks to display (default: auto-fit terminal).
        #[arg(long)]
        weeks: Option<usize>,
    },
    /// Show stats summary, or detail for a single habit.
    Stats { name: Option<String> },
    /// Dump raw event log lines (optionally filter by habit).
    Log { name: Option<String> },
}

const RESERVED: &[&str] = &[
    "mark", "undo", "add", "rm", "list", "show", "stats", "log", "help",
];

/// If the first non-binary arg is a habit name (not a subcommand or flag),
/// inject "mark" so `kutimoj teeth` becomes `kutimoj mark teeth`.
fn preprocess(mut argv: Vec<String>) -> Vec<String> {
    if argv.len() >= 2 {
        let first = &argv[1];
        let is_flag = first.starts_with('-');
        let is_subcommand = RESERVED.contains(&first.as_str());
        if !is_flag && !is_subcommand {
            argv.insert(1, "mark".to_string());
        }
    }
    argv
}

pub fn run() -> Result<()> {
    let argv: Vec<String> = std::env::args().collect();
    let argv = preprocess(argv);
    let cli = Cli::parse_from(argv);

    let color = !cli.no_color
        && std::env::var_os("NO_COLOR").is_none()
        && io::stdout().is_terminal();
    let json = cli.json;

    match cli.command {
        None => cmd_show(None, json, color),
        Some(Command::Show { weeks }) => cmd_show(weeks, json, color),
        Some(Command::Mark { name, when }) => cmd_set(&name, when.as_deref(), true, color),
        Some(Command::Undo { name, when }) => cmd_set(&name, when.as_deref(), false, color),
        Some(Command::Add { name }) => cmd_add(&name),
        Some(Command::Rm { name }) => cmd_rm(&name),
        Some(Command::List) => cmd_list(json),
        Some(Command::Stats { name }) => cmd_stats(name.as_deref(), json, color),
        Some(Command::Log { name }) => cmd_log(name.as_deref()),
    }
}

fn cmd_show(weeks_arg: Option<usize>, json: bool, color: bool) -> Result<()> {
    let habits = config::load_habits()?;
    let state = log::load_state()?;
    let today = crate::today()?;

    let label_w = habits
        .habits
        .iter()
        .map(|h| h.name.len())
        .max()
        .unwrap_or(8)
        .max(8);
    let weeks = weeks_arg.unwrap_or_else(|| {
        if io::stdout().is_terminal() {
            render::auto_weeks(label_w)
        } else {
            8
        }
    });

    if json {
        let out = render::heatmap_json(&habits.habits, &state, today, weeks)?;
        println!("{out}");
    } else {
        print!("{}", render::heatmap(&habits.habits, &state, today, weeks, color));
    }
    Ok(())
}

fn cmd_set(name: &str, when: Option<&str>, done: bool, color: bool) -> Result<()> {
    let habits = config::load_habits()?;
    let habit = habits
        .find(name)
        .cloned()
        .ok_or_else(|| anyhow!("unknown habit: {name} (try `kutimoj add {name}`)"))?;
    let today = crate::today()?;
    let date = date::parse_when(when.unwrap_or("today"), today)?;
    if date < habit.created {
        bail!(
            "'{name}' wasn't started until {} — can't mark {date}",
            habit.created
        );
    }

    // Skip writing duplicate state to keep the log lean.
    let already = log::is_done(&log::load_state()?, name, date);
    if already == done {
        let glyph = if done { "✓" } else { "·" };
        let prefix = paint(glyph, color, Color::Dim);
        let action = if done { "already marked" } else { "already not marked" };
        println!("{prefix} {name} — {date} ({action})");
        return Ok(());
    }

    log::append(name, date, done)?;
    let state = log::load_state()?;
    let s = stats::compute(&habit, &state, today);

    let glyph_str = if done { "✓" } else { "·" };
    let glyph = paint(glyph_str, color, if done { Color::Green } else { Color::Dim });
    let date_str = if date == today {
        format!("{} ({})", date, weekday_short(date))
    } else {
        format!("{} ({})", date, weekday_short(date))
    };
    let suffix = format!("({}-day streak)", s.current_streak);
    let suffix = paint(&suffix, color, Color::Dim);
    println!("{glyph} {name} — {date_str}  {suffix}");
    Ok(())
}

fn cmd_add(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        bail!("habit name cannot be empty");
    }
    if RESERVED.contains(&name) {
        bail!("'{name}' is a reserved word; pick a different habit name");
    }
    let mut habits = config::load_habits()?;
    if habits.find(name).is_some() {
        bail!("habit '{name}' already exists");
    }
    let today = crate::today()?;
    habits.habits.push(Habit {
        name: name.to_string(),
        created: today,
    });
    config::save_habits(&habits)?;
    println!("added '{name}' (started {today})");
    Ok(())
}

fn cmd_rm(name: &str) -> Result<()> {
    let mut habits = config::load_habits()?;
    let pos = habits
        .position(name)
        .ok_or_else(|| anyhow!("unknown habit: {name}"))?;
    habits.habits.remove(pos);
    config::save_habits(&habits)?;
    println!("removed '{name}' (event log preserved)");
    Ok(())
}

fn cmd_list(json: bool) -> Result<()> {
    let habits = config::load_habits()?;
    if json {
        println!("{}", render::list_json(&habits.habits)?);
        return Ok(());
    }
    if habits.habits.is_empty() {
        println!("no habits yet — add one with `kutimoj add <name>`");
        return Ok(());
    }
    for h in &habits.habits {
        println!("{}  (since {})", h.name, h.created);
    }
    Ok(())
}

fn cmd_stats(name: Option<&str>, json: bool, color: bool) -> Result<()> {
    let habits = config::load_habits()?;
    let state = log::load_state()?;
    let today = crate::today()?;

    if let Some(name) = name {
        let habit = habits
            .find(name)
            .cloned()
            .ok_or_else(|| anyhow!("unknown habit: {name}"))?;
        if json {
            print!("{}", render::stats_json(std::slice::from_ref(&habit), &state, today)?);
            println!();
        } else {
            print!("{}", render::stats_detail(&habit, &state, today));
        }
    } else if json {
        print!("{}", render::stats_json(&habits.habits, &state, today)?);
        println!();
    } else {
        print!("{}", render::stats_summary(&habits.habits, &state, today, color));
    }
    Ok(())
}

fn cmd_log(name: Option<&str>) -> Result<()> {
    let path = config::log_path()?;
    if !path.exists() {
        return Ok(());
    }
    let f = std::fs::File::open(&path).with_context(|| format!("opening {}", path.display()))?;
    let reader = BufReader::new(f);
    for line in reader.lines() {
        let line = line?;
        if let Some(filter) = name {
            match serde_json::from_str::<log::Event>(&line) {
                Ok(e) if e.habit == filter => println!("{line}"),
                _ => continue,
            }
        } else {
            println!("{line}");
        }
    }
    Ok(())
}

#[derive(Copy, Clone)]
enum Color {
    Green,
    Dim,
}

fn paint(s: &str, color: bool, c: Color) -> String {
    if !color {
        return s.to_string();
    }
    match c {
        Color::Green => s.green().to_string(),
        Color::Dim => s.bright_black().to_string(),
    }
}

fn weekday_short(d: jiff::civil::Date) -> &'static str {
    use jiff::civil::Weekday::*;
    match d.weekday() {
        Monday => "Mon",
        Tuesday => "Tue",
        Wednesday => "Wed",
        Thursday => "Thu",
        Friday => "Fri",
        Saturday => "Sat",
        Sunday => "Sun",
    }
}
