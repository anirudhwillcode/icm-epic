use super::{err, CmdResult};
use crate::state::AppState;
use tauri::State;

#[tauri::command(async)]
pub fn term_open(state: State<'_, AppState>, epic: String, session: String, cols: u16, rows: u16) -> CmdResult<String> {
    state.term.open(&state.ctx(), &epic, &session, cols, rows).map_err(err)
}

#[tauri::command(async)]
pub fn term_write(state: State<'_, AppState>, term_id: String, data: String) -> CmdResult<()> {
    state.term.write(&term_id, data.as_bytes()).map_err(err)
}

#[tauri::command(async)]
pub fn term_resize(state: State<'_, AppState>, term_id: String, cols: u16, rows: u16) -> CmdResult<()> {
    state.term.resize(&term_id, cols, rows).map_err(err)
}

#[tauri::command(async)]
pub fn term_close(state: State<'_, AppState>, term_id: String) -> CmdResult<()> {
    state.term.close(&term_id).map_err(err)
}
