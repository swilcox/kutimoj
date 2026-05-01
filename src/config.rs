use anyhow::{Context, Result};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Habit {
    pub name: String,
    pub created: Date,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Habits {
    #[serde(default, rename = "habit")]
    pub habits: Vec<Habit>,
}

impl Habits {
    pub fn find(&self, name: &str) -> Option<&Habit> {
        self.habits.iter().find(|h| h.name == name)
    }

    pub fn position(&self, name: &str) -> Option<usize> {
        self.habits.iter().position(|h| h.name == name)
    }
}

pub fn config_dir() -> Result<PathBuf> {
    if let Ok(p) = std::env::var("KUTIMOJ_CONFIG_DIR") {
        return Ok(PathBuf::from(p));
    }
    let base = dirs::config_dir().context("could not resolve home config dir")?;
    Ok(base.join("kutimoj"))
}

pub fn habits_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("habits.toml"))
}

pub fn log_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("log.jsonl"))
}

pub fn ensure_dir() -> Result<PathBuf> {
    let dir = config_dir()?;
    fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    Ok(dir)
}

pub fn load_habits() -> Result<Habits> {
    let path = habits_path()?;
    if !path.exists() {
        return Ok(Habits::default());
    }
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let habits: Habits = toml::from_str(&text)
        .with_context(|| format!("parsing {}", path.display()))?;
    Ok(habits)
}

pub fn save_habits(habits: &Habits) -> Result<()> {
    ensure_dir()?;
    let path = habits_path()?;
    let text = toml::to_string_pretty(habits).context("serializing habits.toml")?;

    let tmp = path.with_extension("toml.tmp");
    {
        let mut f = fs::File::create(&tmp)
            .with_context(|| format!("creating {}", tmp.display()))?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, &path).with_context(|| format!("renaming into {}", path.display()))?;
    Ok(())
}
