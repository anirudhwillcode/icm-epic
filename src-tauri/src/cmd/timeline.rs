use super::{err, open_path, CmdResult};
use crate::state::AppState;
use icm_core::{Event, Task};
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
pub fn delete_event(state: State<'_, AppState>, epic: String, index: usize, event: Event) -> CmdResult<Event> {
    icm_timeline::delete_event(&state.ctx(), &epic, index, &event).map_err(err)
}

#[tauri::command(async)]
pub fn restore_event(state: State<'_, AppState>, epic: String, index: usize, event: Event) -> CmdResult<Event> {
    icm_timeline::restore_event(&state.ctx(), &epic, index, &event).map_err(err)
}

#[tauri::command(async)]
pub fn add_task(state: State<'_, AppState>, epic: String, text: String) -> CmdResult<Vec<Task>> {
    icm_timeline::add_task(&state.ctx(), &epic, &text).map_err(err)
}

#[tauri::command(async)]
pub fn set_task(state: State<'_, AppState>, epic: String, index: usize, done: bool) -> CmdResult<Vec<Task>> {
    icm_timeline::set_task(&state.ctx(), &epic, index, done).map_err(err)
}

#[tauri::command(async)]
pub fn remove_task(state: State<'_, AppState>, epic: String, index: usize) -> CmdResult<Vec<Task>> {
    icm_timeline::remove_task(&state.ctx(), &epic, index).map_err(err)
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
