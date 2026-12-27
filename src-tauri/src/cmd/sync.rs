use super::{err, CmdResult};
use crate::state::AppState;
use icm_core::SyncStatus;
use tauri::State;

#[tauri::command(async)]
pub fn sync_status(state: State<'_, AppState>) -> CmdResult<SyncStatus> {
    icm_sync::sync_status(&state.ctx()).map_err(err)
}

#[tauri::command(async)]
pub fn sync_now(state: State<'_, AppState>) -> CmdResult<SyncStatus> {
    icm_sync::sync_now(&state.ctx()).map_err(err)
}

#[tauri::command(async)]
pub fn connect_github(state: State<'_, AppState>, private: bool) -> CmdResult<SyncStatus> {
    icm_sync::connect_github(&state.ctx(), private).map_err(err)
}
