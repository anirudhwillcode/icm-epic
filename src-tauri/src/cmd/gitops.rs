use super::{err, CmdResult};
use crate::state::AppState;
use icm_core::{PrInfo, PushResult};
use std::collections::BTreeMap;
use tauri::{AppHandle, State};

#[tauri::command(async)]
pub fn epic_repo_status(state: State<'_, AppState>, epic: String) -> CmdResult<BTreeMap<String, PrInfo>> {
    icm_gitops::epic_repo_status(&state.ctx(), &epic).map_err(err)
}

#[tauri::command(async)]
pub fn push_session(state: State<'_, AppState>, epic: String, session: String) -> CmdResult<Vec<PushResult>> {
    icm_gitops::push_session(&state.ctx(), &epic, &session).map_err(err)
}

#[tauri::command(async)]
pub fn open_branch_on_github(app: AppHandle, state: State<'_, AppState>, epic: String, repo: String) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let url = icm_gitops::branch_url(&state.ctx(), &epic, &repo).map_err(err)?;
    if !url.starts_with("https://") {
        return Err(format!("invalid input: not an https URL: {url}"));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}
