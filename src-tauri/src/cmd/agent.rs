use super::{err, parse, CmdResult};
use crate::state::AppState;
use icm_core::Session;
use tauri::State;

#[tauri::command(async)]
pub fn list_sessions(state: State<'_, AppState>, epic: String) -> CmdResult<Vec<Session>> {
    state.agent.list_sessions(&state.ctx(), &epic).map_err(err)
}

#[tauri::command(async)]
pub fn create_session(state: State<'_, AppState>, epic: String) -> CmdResult<Session> {
    state.agent.create_session(&state.ctx(), &epic).map_err(err)
}

#[tauri::command(async)]
pub fn rename_session(state: State<'_, AppState>, epic: String, session: String, name: String) -> CmdResult<Session> {
    state
        .agent
        .rename_session(&state.ctx(), &epic, &session, &name)
        .map_err(err)
}

#[tauri::command(async)]
pub fn delete_session(state: State<'_, AppState>, epic: String, session: String) -> CmdResult<()> {
    state.agent.delete_session(&state.ctx(), &epic, &session).map_err(err)
}

#[tauri::command(async)]
pub fn send_message(state: State<'_, AppState>, epic: String, session: String, text: String) -> CmdResult<Session> {
    state
        .agent
        .send_message(&state.ctx(), &epic, &session, &text)
        .map_err(err)
}

#[tauri::command(async)]
pub fn stop_session(state: State<'_, AppState>, epic: String, session: String) -> CmdResult<Session> {
    state.agent.stop_session(&state.ctx(), &epic, &session).map_err(err)
}

#[tauri::command(async)]
pub fn set_session_mode(state: State<'_, AppState>, epic: String, session: String, mode: String) -> CmdResult<Session> {
    state
        .agent
        .set_session_mode(&state.ctx(), &epic, &session, parse(&mode)?)
        .map_err(err)
}

#[tauri::command(async)]
pub fn answer_ask(state: State<'_, AppState>, epic: String, session: String, approve: bool) -> CmdResult<Session> {
    state
        .agent
        .answer_ask(&state.ctx(), &epic, &session, approve)
        .map_err(err)
}
