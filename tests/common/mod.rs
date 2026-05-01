use assert_cmd::Command;
use std::path::PathBuf;
use tempfile::TempDir;

/// Test environment: a fresh config dir + pinned "today" date.
pub struct Env {
    _tmp: TempDir,
    pub config_dir: PathBuf,
    pub today: &'static str,
}

impl Env {
    pub fn new() -> Self {
        Self::on("2026-04-30")
    }

    pub fn on(today: &'static str) -> Self {
        let tmp = TempDir::new().expect("creating tempdir");
        let config_dir = tmp.path().to_path_buf();
        Env {
            _tmp: tmp,
            config_dir,
            today,
        }
    }

    /// Build a `kutimoj` command with the test env set.
    pub fn cmd(&self) -> Command {
        let mut cmd = Command::cargo_bin("kutimoj").expect("kutimoj binary");
        cmd.env("KUTIMOJ_CONFIG_DIR", &self.config_dir);
        cmd.env("KUTIMOJ_TODAY", self.today);
        cmd.env_remove("NO_COLOR");
        cmd
    }

    /// Build a command pinned to a specific date (for time-travel tests against the same data).
    pub fn cmd_on(&self, day: &str) -> Command {
        let mut cmd = self.cmd();
        cmd.env("KUTIMOJ_TODAY", day);
        cmd
    }

    pub fn habits_path(&self) -> PathBuf {
        self.config_dir.join("habits.toml")
    }

    pub fn log_path(&self) -> PathBuf {
        self.config_dir.join("log.jsonl")
    }
}
