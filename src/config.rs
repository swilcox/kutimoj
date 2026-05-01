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
    let kutimoj = std::env::var("KUTIMOJ_CONFIG_DIR").ok();
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    let home = dirs::home_dir().context("could not resolve home directory")?;
    Ok(resolve_config_dir(kutimoj.as_deref(), xdg.as_deref(), &home))
}

fn resolve_config_dir(
    kutimoj_var: Option<&str>,
    xdg_config_home: Option<&str>,
    home: &std::path::Path,
) -> PathBuf {
    if let Some(p) = kutimoj_var.filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    if let Some(xdg) = xdg_config_home.filter(|p| !p.is_empty()) {
        return PathBuf::from(xdg).join("kutimoj");
    }
    home.join(".config").join("kutimoj")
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn resolves_dotconfig_by_default() {
        let home = Path::new("/home/alice");
        let resolved = resolve_config_dir(None, None, home);
        assert_eq!(resolved, Path::new("/home/alice/.config/kutimoj"));
    }

    #[test]
    fn xdg_config_home_takes_precedence_over_default() {
        let home = Path::new("/home/alice");
        let resolved = resolve_config_dir(None, Some("/custom/xdg"), home);
        assert_eq!(resolved, Path::new("/custom/xdg/kutimoj"));
    }

    #[test]
    fn kutimoj_var_overrides_everything() {
        let home = Path::new("/home/alice");
        let resolved = resolve_config_dir(Some("/explicit"), Some("/custom/xdg"), home);
        assert_eq!(resolved, Path::new("/explicit"));
    }

    #[test]
    fn empty_env_vars_are_treated_as_unset() {
        let home = Path::new("/home/alice");
        let resolved = resolve_config_dir(Some(""), Some(""), home);
        assert_eq!(resolved, Path::new("/home/alice/.config/kutimoj"));
    }
}
