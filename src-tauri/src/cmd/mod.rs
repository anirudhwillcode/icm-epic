//! Thin Tauri command wrappers, one file per domain. Each wrapper takes the
//! state, calls one crate function and maps the error to a String.
//! The contract is `docs/API.md`.
pub mod agent;
pub mod config;
pub mod epics;
pub mod files;
pub mod gitops;
pub mod repos;
pub mod sync;
pub mod term;
pub mod timeline;

/// The result type of every command. Errors reach the UI as text.
pub type CmdResult<T> = Result<T, String>;

/// Maps a domain error to the text the UI shows.
pub fn err(e: icm_core::Error) -> String {
    e.to_string()
}

/// Parses an enum argument (status, kind, mode).
pub fn parse<T: std::str::FromStr<Err = icm_core::Error>>(v: &str) -> CmdResult<T> {
    v.parse().map_err(err)
}

/// Opens a path with the system default app.
pub fn open_path<R: tauri::Runtime>(app: &tauri::AppHandle<R>, path: &std::path::Path) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use icm_core::{EpicStatus, Error};

    #[test]
    fn errors_become_text() {
        assert_eq!(err(Error::NotImplemented("x")), "not implemented: x");
        assert_eq!(parse::<EpicStatus>("done").unwrap(), EpicStatus::Done);
        assert!(parse::<EpicStatus>("gone").unwrap_err().contains("gone"));
    }
}
