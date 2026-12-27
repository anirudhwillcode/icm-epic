use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// App settings. Saved in `<home>/config.json`.
///
/// `home` is where the app keeps its own data (`~/.icm`, or `ICM_HOME`).
/// It is resolved at load time and is not saved. `root` is the workspace
/// root (`~/ICM`); `ICM_ROOT` overrides it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub root: PathBuf,
    pub home: PathBuf,
    /// Branch name for a session worktree. Placeholders: `{epic}`, `{session}`.
    pub branch_template: String,
    /// The base branch for new pull requests.
    pub pr_base: String,
    /// The claude CLI to run. Only the official CLI is supported.
    pub claude_bin: String,
    pub git_bin: String,
    pub gh_bin: String,
    /// `light`, `dark` or `system`.
    pub theme: String,
}

impl Default for Config {
    fn default() -> Self {
        Self::defaults(PathBuf::new(), PathBuf::new())
    }
}

impl Config {
    pub fn defaults(home: PathBuf, root: PathBuf) -> Self {
        Self {
            root,
            home,
            branch_template: "feature/{epic}".into(),
            pr_base: "dev".into(),
            claude_bin: "claude".into(),
            git_bin: "git".into(),
            gh_bin: "gh".into(),
            theme: "system".into(),
        }
    }

    /// Loads the config from the real environment and the user home.
    pub fn load() -> Result<Self> {
        let user_home = user_home();
        Self::load_with(&|k: &str| std::env::var(k).ok(), &user_home)
    }

    /// Loads the config with an injected environment, for tests.
    pub fn load_with(env: &dyn Fn(&str) -> Option<String>, user_home: &Path) -> Result<Self> {
        let home = env("ICM_HOME")
            .map(|h| expand_tilde(Path::new(&h), user_home))
            .unwrap_or_else(|| user_home.join(".icm"));
        let file = home.join("config.json");
        let mut cfg = if file.exists() {
            let raw = std::fs::read_to_string(&file)?;
            serde_json::from_str::<Config>(&raw).map_err(|e| Error::Invalid(format!("{}: {e}", file.display())))?
        } else {
            Config::default()
        };
        cfg.home = home;
        cfg.root = match env("ICM_ROOT") {
            Some(r) => expand_tilde(Path::new(&r), user_home),
            None if cfg.root.as_os_str().is_empty() => user_home.join("ICM"),
            None => expand_tilde(&cfg.root, user_home),
        };
        Ok(cfg)
    }

    pub fn config_file(&self) -> PathBuf {
        self.home.join("config.json")
    }

    /// Writes `<home>/config.json`. `home` itself is not written.
    pub fn save(&self) -> Result<()> {
        let mut v = serde_json::to_value(self)?;
        if let Some(o) = v.as_object_mut() {
            o.remove("home");
        }
        crate::workspace::atomic_write(
            &self.config_file(),
            (serde_json::to_string_pretty(&v)? + "\n").as_bytes(),
        )?;
        Ok(())
    }
}

/// Replaces a leading `~` with the user's home folder.
/// The user's home folder: `HOME`, then `USERPROFILE` (Windows), then `.`.
pub fn user_home() -> PathBuf {
    user_home_from(&|k: &str| std::env::var(k).ok())
}

/// `user_home` with an injected environment, for tests.
pub fn user_home_from(env: &dyn Fn(&str) -> Option<String>) -> PathBuf {
    ["HOME", "USERPROFILE"]
        .iter()
        .filter_map(|k| env(k))
        .find(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn expand_tilde(p: &Path, user_home: &Path) -> PathBuf {
    match p.strip_prefix("~") {
        Ok(rest) => user_home.join(rest),
        Err(_) => p.to_path_buf(),
    }
}
