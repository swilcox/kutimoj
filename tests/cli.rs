mod common;

use common::Env;
use predicates::prelude::*;
use serde_json::Value;

// ---------- list / add / rm ----------

#[test]
fn list_empty_initially() {
    let env = Env::new();
    env.cmd()
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("no habits yet"));
}

#[test]
fn add_then_list_shows_habit() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd()
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("teeth"))
        .stdout(predicate::str::contains("2026-04-30"));
}

#[test]
fn add_writes_habits_toml() {
    let env = Env::new();
    env.cmd().args(["add", "walking"]).assert().success();
    let toml = std::fs::read_to_string(env.habits_path()).unwrap();
    assert!(toml.contains("name = \"walking\""), "toml: {toml}");
    assert!(toml.contains("created = \"2026-04-30\""), "toml: {toml}");
}

#[test]
fn add_duplicate_fails() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd()
        .args(["add", "teeth"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("already exists"));
}

#[test]
fn add_reserved_word_fails() {
    let env = Env::new();
    env.cmd()
        .args(["add", "help"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("reserved"));
}

#[test]
fn rm_removes_from_habits_toml_but_preserves_log() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    env.cmd().args(["rm", "teeth"]).assert().success();
    let toml = std::fs::read_to_string(env.habits_path()).unwrap();
    assert!(!toml.contains("teeth"), "habit should be gone: {toml}");
    let log = std::fs::read_to_string(env.log_path()).unwrap();
    assert!(log.contains("teeth"), "log should preserve history: {log}");
}

#[test]
fn rm_unknown_fails() {
    let env = Env::new();
    env.cmd()
        .args(["rm", "nope"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown habit"));
}

// ---------- mark / undo ----------

#[test]
fn mark_unknown_habit_fails() {
    let env = Env::new();
    env.cmd()
        .arg("teeth")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown habit"));
}

#[test]
fn bare_habit_name_marks_today() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd()
        .arg("teeth")
        .assert()
        .success()
        .stdout(predicate::str::contains("teeth"))
        .stdout(predicate::str::contains("2026-04-30"));
    let log = std::fs::read_to_string(env.log_path()).unwrap();
    assert!(log.contains("\"date\":\"2026-04-30\""), "log: {log}");
    assert!(log.contains("\"done\":true"), "log: {log}");
}

#[test]
fn explicit_mark_subcommand_works() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().args(["mark", "teeth"]).assert().success();
    let log = std::fs::read_to_string(env.log_path()).unwrap();
    assert!(log.contains("\"date\":\"2026-04-30\""));
}

#[test]
fn backdate_yesterday_works() {
    let env = Env::new();
    env.cmd_on("2026-04-01").args(["add", "teeth"]).assert().success();
    env.cmd().args(["teeth", "yesterday"]).assert().success();
    let log = std::fs::read_to_string(env.log_path()).unwrap();
    assert!(log.contains("\"date\":\"2026-04-29\""), "log: {log}");
}

#[test]
fn backdate_iso_works() {
    let env = Env::new();
    env.cmd_on("2026-04-01").args(["add", "teeth"]).assert().success();
    env.cmd().args(["teeth", "2026-04-15"]).assert().success();
    let log = std::fs::read_to_string(env.log_path()).unwrap();
    assert!(log.contains("\"date\":\"2026-04-15\""), "log: {log}");
}

#[test]
fn backdate_n_days_works() {
    let env = Env::new();
    env.cmd_on("2026-04-01").args(["add", "teeth"]).assert().success();
    env.cmd().args(["teeth", "3d"]).assert().success();
    let log = std::fs::read_to_string(env.log_path()).unwrap();
    assert!(log.contains("\"date\":\"2026-04-27\""), "log: {log}");
}

#[test]
fn backdate_weekday_works() {
    // 2026-04-30 is a Thursday; "mon" → 2026-04-27
    let env = Env::new();
    env.cmd_on("2026-04-01").args(["add", "teeth"]).assert().success();
    env.cmd().args(["teeth", "mon"]).assert().success();
    let log = std::fs::read_to_string(env.log_path()).unwrap();
    assert!(log.contains("\"date\":\"2026-04-27\""), "log: {log}");
}

#[test]
fn backdate_before_creation_fails() {
    let env = Env::new();
    // Habit created today (2026-04-30); marking yesterday is before creation.
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd()
        .args(["teeth", "yesterday"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("wasn't started"));
}

#[test]
fn future_date_rejected() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd()
        .args(["teeth", "2026-05-01"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("future"));
}

#[test]
fn marking_twice_is_idempotent() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    env.cmd()
        .arg("teeth")
        .assert()
        .success()
        .stdout(predicate::str::contains("already marked"));
    // Log should still have only one event for today.
    let log = std::fs::read_to_string(env.log_path()).unwrap();
    let count = log.matches("\"date\":\"2026-04-30\"").count();
    assert_eq!(count, 1, "expected single event, got log: {log}");
}

#[test]
fn undo_unmarks() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    env.cmd().args(["undo", "teeth"]).assert().success();
    // Stats should now show streak 0
    let out = env
        .cmd()
        .args(["stats", "teeth"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    assert!(
        s.contains("current streak    0"),
        "expected streak 0 after undo, got: {s}"
    );
}

// ---------- show / heatmap ----------

#[test]
fn show_with_no_habits_is_friendly() {
    let env = Env::new();
    env.cmd()
        .assert()
        .success()
        .stdout(predicate::str::contains("no habits yet"));
}

#[test]
fn show_renders_done_glyph_for_marked_day() {
    let env = Env::new();
    // Habit created early so missed days exist within the window.
    env.cmd_on("2026-04-01")
        .args(["add", "teeth"])
        .assert()
        .success();
    env.cmd().arg("teeth").assert().success();
    let out = env
        .cmd()
        .args(["show", "--weeks", "2"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("teeth"), "{s}");
    assert!(s.contains("■"), "expected done glyph in: {s}");
    assert!(s.contains("·"), "expected missed glyph in: {s}");
}

#[test]
fn show_no_color_has_no_ansi() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    let out = env
        .cmd()
        .arg("--no-color")
        .args(["show", "--weeks", "2"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    assert!(!s.contains('\x1b'), "expected no ANSI escape in: {s:?}");
}

#[test]
fn show_respects_no_color_env() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    let out = env
        .cmd()
        .env("NO_COLOR", "1")
        .args(["show", "--weeks", "2"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    assert!(!s.contains('\x1b'), "NO_COLOR not honored: {s:?}");
}

#[test]
fn show_streak_count_grows() {
    let env = Env::on("2026-04-30");
    env.cmd().args(["add", "teeth"]).assert().success();
    // Created today; can only mark today.
    env.cmd().arg("teeth").assert().success();
    let out = env
        .cmd()
        .args(["show", "--weeks", "2"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("1d"), "expected 1d streak in: {s}");
}

// ---------- stats ----------

#[test]
fn stats_summary_lists_habits() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().args(["add", "walking"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    let out = env
        .cmd()
        .arg("stats")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("teeth"));
    assert!(s.contains("walking"));
    assert!(s.contains("current"));
    assert!(s.contains("all-time"));
}

#[test]
fn stats_detail_shows_streak_and_started() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    let out = env
        .cmd()
        .args(["stats", "teeth"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("teeth"));
    assert!(s.contains("current streak"));
    assert!(s.contains("longest streak"));
    assert!(s.contains("started"));
    assert!(s.contains("2026-04-30"));
    assert!(s.contains("total marks"));
}

#[test]
fn stats_unknown_habit_fails() {
    let env = Env::new();
    env.cmd()
        .args(["stats", "nope"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown habit"));
}

// ---------- multi-day streak math (end-to-end) ----------

#[test]
fn three_consecutive_days_yields_streak_three() {
    // Start the habit early enough to backdate marks.
    let env = Env::on("2026-04-25");
    env.cmd().args(["add", "teeth"]).assert().success();

    // Time-travel forward and mark three days in a row, including today.
    env.cmd_on("2026-04-30")
        .args(["teeth", "2026-04-28"])
        .assert()
        .success();
    env.cmd_on("2026-04-30")
        .args(["teeth", "2026-04-29"])
        .assert()
        .success();
    env.cmd_on("2026-04-30")
        .args(["teeth", "2026-04-30"])
        .assert()
        .success();

    let out = env
        .cmd_on("2026-04-30")
        .args(["stats", "teeth"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    assert!(
        s.contains("current streak    3"),
        "expected streak 3, got: {s}"
    );
}

// ---------- JSON output ----------

#[test]
fn list_json_is_array() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().args(["add", "walking"]).assert().success();
    let out = env
        .cmd()
        .args(["--json", "list"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    let v: Value = serde_json::from_str(&s).expect("valid JSON");
    let arr = v.as_array().expect("top-level array");
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["name"], "teeth");
    assert_eq!(arr[1]["name"], "walking");
    assert_eq!(arr[0]["created"], "2026-04-30");
}

#[test]
fn stats_json_has_expected_schema() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    let out = env
        .cmd()
        .args(["--json", "stats"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    let v: Value = serde_json::from_str(&s).expect("valid JSON");
    let arr = v.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    let h = &arr[0];
    assert_eq!(h["name"], "teeth");
    assert_eq!(h["current_streak"], 1);
    assert_eq!(h["best_streak"], 1);
    assert_eq!(h["last_7"]["done"], 1);
    assert_eq!(h["last_7"]["of"], 1);
    assert_eq!(h["all_time"]["done"], 1);
    assert_eq!(h["all_time"]["of"], 1);
    assert_eq!(h["started"], "2026-04-30");
}

#[test]
fn show_json_has_today_and_habit_days() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    let out = env
        .cmd()
        .args(["--json", "show", "--weeks", "1"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    let v: Value = serde_json::from_str(&s).expect("valid JSON");
    assert_eq!(v["today"], "2026-04-30");
    assert_eq!(v["weeks"], 1);
    let habits = v["habits"].as_array().unwrap();
    assert_eq!(habits.len(), 1);
    let teeth = &habits[0];
    assert_eq!(teeth["name"], "teeth");
    assert_eq!(teeth["current_streak"], 1);
    let days = teeth["days"].as_array().unwrap();
    // Habit started today, so only today's day appears
    assert_eq!(days.len(), 1);
    assert_eq!(days[0]["date"], "2026-04-30");
    assert_eq!(days[0]["done"], true);
}

#[test]
fn bare_kutimoj_with_json_outputs_show_json() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    let out = env
        .cmd()
        .arg("--json")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    let v: Value = serde_json::from_str(&s).expect("valid JSON");
    assert!(v["today"].is_string());
    assert!(v["habits"].is_array());
}

// ---------- log dump ----------

#[test]
fn log_outputs_jsonl_lines() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    let out = env
        .cmd()
        .arg("log")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    let line = s.lines().next().expect("at least one line");
    let v: Value = serde_json::from_str(line).expect("each line is JSON");
    assert_eq!(v["habit"], "teeth");
    assert_eq!(v["date"], "2026-04-30");
    assert_eq!(v["done"], true);
}

#[test]
fn log_filters_by_habit() {
    let env = Env::new();
    env.cmd().args(["add", "teeth"]).assert().success();
    env.cmd().args(["add", "walking"]).assert().success();
    env.cmd().arg("teeth").assert().success();
    env.cmd().arg("walking").assert().success();
    let out = env
        .cmd()
        .args(["log", "teeth"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(out).unwrap();
    for line in s.lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        assert_eq!(v["habit"], "teeth", "filter leaked walking: {line}");
    }
    assert!(!s.is_empty());
}
