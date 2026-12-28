use super::{err, open_path, parse, CmdResult};
use crate::state::AppState;
use icm_core::{FileEntry, FilePreview, Upload};
use std::path::PathBuf;
use tauri::{AppHandle, State};

#[tauri::command(async)]
pub fn upload_files(state: State<'_, AppState>, epic: String, paths: Vec<String>) -> CmdResult<Vec<Upload>> {
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    icm_files::upload_files(&state.ctx(), &epic, &paths).map_err(err)
}

#[tauri::command(async)]
pub fn paste_image(state: State<'_, AppState>, epic: String, ext: String, data: String) -> CmdResult<Upload> {
    icm_files::paste_image(&state.ctx(), &epic, &ext, &data).map_err(err)
}

#[tauri::command(async)]
pub fn make_deliverable(
    state: State<'_, AppState>,
    epic: String,
    name: String,
    purpose: String,
) -> CmdResult<FileEntry> {
    icm_files::make_deliverable(&state.ctx(), &epic, &name, &purpose).map_err(err)
}

#[tauri::command(async)]
pub fn set_purpose(state: State<'_, AppState>, epic: String, name: String, purpose: String) -> CmdResult<FileEntry> {
    icm_files::set_purpose(&state.ctx(), &epic, &name, &purpose).map_err(err)
}

#[tauri::command(async)]
pub fn remove_file(state: State<'_, AppState>, epic: String, kind: String, name: String) -> CmdResult<()> {
    icm_files::remove_file(&state.ctx(), &epic, parse(&kind)?, &name).map_err(err)
}

#[tauri::command(async)]
pub fn open_file(
    app: AppHandle,
    state: State<'_, AppState>,
    epic: String,
    kind: String,
    name: String,
) -> CmdResult<()> {
    let p = icm_files::file_path(&state.ctx(), &epic, parse(&kind)?, &name).map_err(err)?;
    open_path(&app, &p)
}

#[tauri::command(async)]
pub fn read_file(state: State<'_, AppState>, epic: String, kind: String, name: String) -> CmdResult<FilePreview> {
    icm_files::read_file(&state.ctx(), &epic, parse(&kind)?, &name).map_err(err)
}

#[tauri::command(async)]
pub fn reveal_file(
    app: AppHandle,
    state: State<'_, AppState>,
    epic: String,
    kind: String,
    name: String,
) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let p = icm_files::file_path(&state.ctx(), &epic, parse(&kind)?, &name).map_err(err)?;
    app.opener().reveal_item_in_dir(p).map_err(|e| e.to_string())
}
