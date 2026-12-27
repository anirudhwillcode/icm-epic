use super::{err, open_path, CmdResult};
use crate::state::AppState;
use icm_core::Event;
use tauri::{AppHandle, State};

#[tauri::command(async)]
pub fn add_milestone(
    state: State<'_, AppState>,
    epic: String,
    title: String,
    date: String,
    planned: bool,
) -> CmdResult<Event> {
    icm_timeline::add_milestone(&state.ctx(), &epic, &title, &date, planned).map_err(err)
}

#[tauri::command(async)]
pub fn complete_milestone(state: State<'_, AppState>, epic: String, title: String) -> CmdResult<Event> {
    icm_timeline::complete_milestone(&state.ctx(), &epic, &title).map_err(err)
}

#[tauri::command(async)]
pub fn add_note(state: State<'_, AppState>, epic: String, text: String) -> CmdResult<Vec<String>> {
    icm_timeline::add_note(&state.ctx(), &epic, &text).map_err(err)
}

#[tauri::command(async)]
pub fn remove_note(state: State<'_, AppState>, epic: String, index: usize) -> CmdResult<Vec<String>> {
    icm_timeline::remove_note(&state.ctx(), &epic, index).map_err(err)
}

#[tauri::command(async)]
pub fn open_main_html(app: AppHandle, state: State<'_, AppState>, epic: String) -> CmdResult<String> {
    let p = icm_timeline::render_main_html(&state.ctx(), &epic).map_err(err)?;
    open_path(&app, &p)?;
    Ok(p.to_string_lossy().into_owned())
}
