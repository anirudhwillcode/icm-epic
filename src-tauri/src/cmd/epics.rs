//! Epics: list, read, create, status, open folder. The epic files are read
//! by `icm_core::epics`; the other slices add their parts when they work.
use super::{err, open_path, parse, CmdResult};
use crate::state::AppState;
use icm_core::{epics, Epic, EpicSummary};
use std::path::PathBuf;
use tauri::{AppHandle, State};

/// The home cards. Session counts come from `.icm/sessions.json`; the agent
/// runtime replaces them when it knows better (live runs).
pub fn summaries(state: &AppState) -> CmdResult<Vec<EpicSummary>> {
    let ctx = state.ctx();
    let mut list = epics::list_epics(&ctx).map_err(err)?;
    for e in &mut list {
        if let Ok(c) = state.agent.counts(&ctx, &e.id) {
            e.sessions = c.total;
            e.needs = c.needs;
            e.busy = c.busy;
        }
    }
    Ok(list)
}

/// The full epic: all its files from icm-core, then files, repo status and
/// sessions from their slices. A part that fails (for example a stub) keeps
/// the value from disk, so one slice does not block the others.
pub fn full_epic(state: &AppState, id: &str) -> CmdResult<Epic> {
    let ctx = state.ctx();
    let mut e = epics::get_epic(&ctx, id).map_err(err)?;
    if let Ok(f) = icm_files::list_files(&ctx, id) {
        e.files = f.files;
        e.uploads = f.uploads;
    }
    if let Ok(p) = icm_gitops::epic_repo_status(&ctx, id) {
        e.prs = p;
    }
    if let Ok(s) = state.agent.list_sessions(&ctx, id) {
        e.sessions = s;
    }
    Ok(e)
}

/// Makes the epic folder. `main.html` comes from icm-timeline when it works.
pub fn make_epic(state: &AppState, name: &str, end: Option<&str>, repos: &[String]) -> CmdResult<Epic> {
    let ctx = state.ctx();
    let e = epics::create_epic(&ctx, name, end, repos).map_err(err)?;
    let _ = icm_timeline::render_main_html(&ctx, &e.id);
    full_epic(state, &e.id)
}

pub fn status(state: &AppState, id: &str, status: &str) -> CmdResult<Epic> {
    epics::set_epic_status(&state.ctx(), id, parse(status)?).map_err(err)?;
    full_epic(state, id)
}

/// The checked folder of an existing epic.
pub fn folder(state: &AppState, id: &str) -> CmdResult<PathBuf> {
    epics::epic_folder(&state.ctx(), id).map_err(err)
}

#[tauri::command(async)]
pub fn list_epics(state: State<'_, AppState>) -> CmdResult<Vec<EpicSummary>> {
    summaries(&state)
}

#[tauri::command(async)]
pub fn get_epic(state: State<'_, AppState>, id: String) -> CmdResult<Epic> {
    full_epic(&state, &id)
}

#[tauri::command(async)]
pub fn create_epic(
    state: State<'_, AppState>,
    name: String,
    end: Option<String>,
    repos: Vec<String>,
) -> CmdResult<Epic> {
    make_epic(&state, &name, end.as_deref(), &repos)
}

#[tauri::command(async)]
pub fn set_epic_status(state: State<'_, AppState>, id: String, status: String) -> CmdResult<Epic> {
    self::status(&state, &id, &status)
}

#[tauri::command(async)]
pub fn open_epic_folder(app: AppHandle, state: State<'_, AppState>, id: String) -> CmdResult<()> {
    open_path(&app, &folder(&state, &id)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use icm_core::{noop_sink, Config, EpicStatus};

    fn state() -> (tempfile::TempDir, AppState) {
        let t = tempfile::tempdir().unwrap();
        let st = AppState::new(
            Config::defaults(t.path().join("home"), t.path().join("ICM")),
            noop_sink(),
        );
        (t, st)
    }

    #[test]
    fn summaries_come_from_disk_while_the_agent_is_a_stub() {
        let (_t, st) = state();
        assert!(summaries(&st).unwrap().is_empty());
        icm_core::epics::create_epic(&st.ctx(), "One", None, &[]).unwrap();
        let s = summaries(&st).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].id.as_str(), s[0].sessions), ("one", 0));
    }

    #[test]
    fn full_epic_keeps_the_disk_parts_when_other_slices_are_stubs() {
        let (_t, st) = state();
        let e = icm_core::epics::create_epic(&st.ctx(), "Two", None, &["r".into()]).unwrap();
        let dir = st.ctx().epic_dir(&e.id).unwrap();
        std::fs::write(dir.join("uploads/a.txt"), "a").unwrap();
        let f = full_epic(&st, &e.id).unwrap();
        assert_eq!(f.uploads.len(), 1, "core lists uploads when icm-files is a stub");
        assert_eq!(f.events.len(), 2);
        // icm-gitops answers: a linked repo with no PR is "none".
        assert_eq!(f.prs.len(), 1);
        assert_eq!(f.prs["r"].s, icm_core::PrState::None);
        assert_eq!(full_epic(&st, "nope").unwrap_err(), "not found: epic nope");
    }

    #[test]
    fn make_and_status_round_trip() {
        let (_t, st) = state();
        let e = make_epic(&st, "Three", Some("2099-01-01"), &[]).unwrap();
        assert_eq!(e.end, "2099-01-01");
        let d = st.ctx().epic_dir(&e.id).unwrap();
        assert!(d.join("AGENTS.md").exists());
        let e = status(&st, &e.id, "paused").unwrap();
        assert_eq!(e.status, EpicStatus::Paused);
        assert!(status(&st, &e.id, "gone").unwrap_err().contains("gone"));
        assert!(make_epic(&st, " ", None, &[]).unwrap_err().starts_with("invalid input"));
    }

    #[test]
    fn folder_is_checked() {
        let (_t, st) = state();
        assert!(folder(&st, "nope").unwrap_err().starts_with("not found"));
        assert!(folder(&st, "../x").unwrap_err().starts_with("invalid input"));
        let e = make_epic(&st, "Four", None, &[]).unwrap();
        assert!(folder(&st, &e.id).unwrap().ends_with("epics/four"));
    }
}
