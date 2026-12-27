use super::{err, CmdResult};
use crate::state::AppState;
use icm_core::RepoRef;
use std::path::Path;
use tauri::State;

#[tauri::command(async)]
pub fn list_repos(state: State<'_, AppState>) -> CmdResult<Vec<RepoRef>> {
    icm_repos::list_repos(&state.ctx()).map_err(err)
}

#[tauri::command(async)]
pub fn add_repo(state: State<'_, AppState>, path: String, role: String) -> CmdResult<RepoRef> {
    icm_repos::add_repo(&state.ctx(), Path::new(&path), &role).map_err(err)
}

#[tauri::command(async)]
pub fn remove_repo(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    icm_repos::remove_repo(&state.ctx(), &id).map_err(err)
}

#[tauri::command(async)]
pub fn link_repos(state: State<'_, AppState>, epic: String, ids: Vec<String>) -> CmdResult<Vec<String>> {
    icm_repos::link_repos(&state.ctx(), &epic, &ids).map_err(err)
}

#[tauri::command(async)]
pub fn unlink_repo(state: State<'_, AppState>, epic: String, id: String) -> CmdResult<Vec<String>> {
    icm_repos::unlink_repo(&state.ctx(), &epic, &id).map_err(err)
}
