//! Settings: read and save `<home>/config.json`.
use super::{err, CmdResult};
use crate::state::AppState;
use icm_core::{expand_tilde, AppEvent, Config, Error};
use std::path::Path;
use tauri::State;

const THEMES: [&str; 3] = ["light", "dark", "system"];

/// Saves the config with the user's real home folder for `~`.
pub fn save_config(state: &AppState, config: Config) -> CmdResult<Config> {
    let user_home = icm_core::user_home();
    save_config_with(state, config, &user_home)
}

/// Checks and saves the config. `home` cannot change at run time; the value
/// from the UI is ignored. A new root restarts the file watcher.
pub fn save_config_with(state: &AppState, config: Config, user_home: &Path) -> CmdResult<Config> {
    let mut c = config;
    c.home = state.config().home;
    if c.root.as_os_str().is_empty() {
        return Err(err(Error::Invalid("root".into())));
    }
    if !THEMES.contains(&c.theme.as_str()) {
        return Err(err(Error::Invalid(format!("theme: {:?}", c.theme))));
    }
    for (name, v) in [
        ("branchTemplate", &mut c.branch_template),
        ("prBase", &mut c.pr_base),
        ("claudeBin", &mut c.claude_bin),
        ("gitBin", &mut c.git_bin),
        ("ghBin", &mut c.gh_bin),
    ] {
        *v = v.trim().to_string();
        if v.is_empty() {
            return Err(err(Error::Invalid(format!("{name} is empty"))));
        }
    }
    c.root = expand_tilde(&c.root, user_home);
    if !c.root.is_absolute() {
        return Err(err(Error::Invalid(format!(
            "root must be an absolute path: {}",
            c.root.display()
        ))));
    }
    let moved = c.root != state.config().root;
    c.save().map_err(err)?;
    state.set_config(c.clone());
    if moved {
        state.restart_watcher();
    }
    state.ctx().emit(AppEvent::WorkspaceChanged { epic: None });
    Ok(c)
}

#[tauri::command(async)]
pub fn get_config(state: State<'_, AppState>) -> CmdResult<Config> {
    Ok(state.config())
}

#[tauri::command(async)]
pub fn set_config(state: State<'_, AppState>, config: Config) -> CmdResult<Config> {
    save_config(&state, config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use icm_core::{AppEvent, EventSink};
    use std::sync::{Arc, Mutex};

    #[test]
    fn save_keeps_home_expands_root_and_restarts_the_watcher() {
        let t = tempfile::tempdir().unwrap();
        let got: Arc<Mutex<Vec<AppEvent>>> = Arc::default();
        let g = got.clone();
        let sink: EventSink = Arc::new(move |e| g.lock().unwrap().push(e));
        let home = t.path().join("home");
        let st = AppState::new(Config::defaults(home.clone(), t.path().join("ICM")), sink);
        let mut c = st.config();
        c.home = "/elsewhere".into();
        c.pr_base = "main".into();
        c.theme = "dark".into();
        c.root = t.path().join("ICM2");
        let out = save_config(&st, c).unwrap();
        assert_eq!(out.home, home, "home cannot change");
        assert_eq!(st.config().pr_base, "main");
        assert!(home.join("config.json").is_file());
        assert!(
            t.path().join("ICM2/epics").is_dir(),
            "the watcher moved to the new root"
        );
        assert!(st.watcher.lock().unwrap().is_some());
        assert!(got.lock().unwrap().contains(&AppEvent::WorkspaceChanged { epic: None }));
    }

    #[test]
    fn save_expands_a_tilde_root() {
        let t = tempfile::tempdir().unwrap();
        let st = AppState::new(
            Config::defaults(t.path().join("h"), t.path().join("ICM")),
            icm_core::noop_sink(),
        );
        let mut c = st.config();
        c.root = "~/x".into();
        let out = save_config_with(&st, c, t.path()).unwrap();
        assert_eq!(out.root, t.path().join("x"));
    }

    #[test]
    fn save_rejects_a_bad_theme_or_an_empty_root() {
        let t = tempfile::tempdir().unwrap();
        let st = AppState::new(
            Config::defaults(t.path().join("h"), t.path().join("ICM")),
            icm_core::noop_sink(),
        );
        let mut c = st.config();
        c.theme = "neon".into();
        assert!(save_config(&st, c).unwrap_err().contains("theme"));
        let mut c = st.config();
        c.root = "".into();
        assert!(save_config(&st, c).unwrap_err().contains("root"));
        assert!(!t.path().join("h/config.json").exists());
    }

    #[test]
    fn save_rejects_empty_settings_and_a_relative_root() {
        let t = tempfile::tempdir().unwrap();
        let st = AppState::new(
            Config::defaults(t.path().join("h"), t.path().join("ICM")),
            icm_core::noop_sink(),
        );
        type Set = fn(&mut Config);
        let cases: [(&str, Set); 5] = [
            ("branchTemplate", |c| c.branch_template = "  ".into()),
            ("prBase", |c| c.pr_base = "".into()),
            ("claudeBin", |c| c.claude_bin = " ".into()),
            ("gitBin", |c| c.git_bin = "".into()),
            ("ghBin", |c| c.gh_bin = "".into()),
        ];
        for (name, set) in cases {
            let mut c = st.config();
            set(&mut c);
            let e = save_config_with(&st, c, t.path()).unwrap_err();
            assert!(e.contains(name), "{name}: {e}");
        }
        let mut c = st.config();
        c.root = "rel/dir".into();
        assert!(save_config_with(&st, c, t.path()).unwrap_err().contains("absolute"));
        assert!(!t.path().join("h/config.json").exists());
    }

    #[test]
    fn save_trims_the_text_settings() {
        let t = tempfile::tempdir().unwrap();
        let st = AppState::new(
            Config::defaults(t.path().join("h"), t.path().join("ICM")),
            icm_core::noop_sink(),
        );
        let mut c = st.config();
        c.branch_template = " icm/{epic} ".into();
        c.pr_base = " main\n".into();
        c.claude_bin = " /opt/claude ".into();
        let out = save_config_with(&st, c, t.path()).unwrap();
        assert_eq!(
            (
                out.branch_template.as_str(),
                out.pr_base.as_str(),
                out.claude_bin.as_str()
            ),
            ("icm/{epic}", "main", "/opt/claude")
        );
    }
}

/// The page with the latest release, for an update that cannot install itself.
pub const RELEASES_URL: &str = "https://github.com/anirudhwillcode/icm-epic/releases/latest";

/// A web link from a Claude reply: http or https only, one line, 2048
/// characters or less.
pub fn web_url(url: &str) -> Result<&str, String> {
    let u = url.trim();
    let scheme = u.starts_with("https://") || u.starts_with("http://");
    if !scheme || u.len() > 2048 || u.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!("invalid input: url {u}"));
    }
    Ok(u)
}

/// Opens a web source of a reply in the browser.
#[tauri::command(async)]
pub fn open_url(app: tauri::AppHandle, url: String) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let u = web_url(&url)?;
    app.opener().open_url(u, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod url_tests {
    use super::web_url;

    #[test]
    fn only_web_links_open() {
        assert_eq!(
            web_url(" https://v2.tauri.app/x?a=1 "),
            Ok("https://v2.tauri.app/x?a=1")
        );
        assert!(web_url("http://localhost:1420").is_ok());
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ssh://h",
            "https://a b",
            "https://a\nb",
            "",
            "HTTPS",
        ] {
            assert!(web_url(bad).is_err(), "{bad}");
        }
        assert!(web_url(&format!("https://{}", "a".repeat(2050))).is_err());
    }
}

/// Opens the Releases page in the browser.
#[tauri::command(async)]
pub fn open_releases(app: tauri::AppHandle) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(RELEASES_URL, None::<&str>)
        .map_err(|e| e.to_string())
}
