//! ICM Epic: the Tauri shell. All logic is in the domain crates; this crate
//! holds the state, the event sink and the thin command wrappers.
pub mod cmd;
pub mod events;
pub mod state;
pub mod watch;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let st = state::AppState::new(state::load_config(), events::tauri_sink(app.handle().clone()));
            st.restart_watcher();
            app.manage(st);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cmd::config::get_config,
            cmd::config::set_config,
            cmd::config::open_releases,
            cmd::config::open_url,
            cmd::epics::list_epics,
            cmd::epics::get_epic,
            cmd::epics::create_epic,
            cmd::epics::set_epic_status,
            cmd::epics::open_epic_folder,
            cmd::timeline::add_milestone,
            cmd::timeline::complete_milestone,
            cmd::timeline::add_note,
            cmd::timeline::remove_note,
            cmd::timeline::delete_event,
            cmd::timeline::restore_event,
            cmd::timeline::add_task,
            cmd::timeline::set_task,
            cmd::timeline::remove_task,
            cmd::timeline::open_main_html,
            cmd::files::upload_files,
            cmd::files::paste_image,
            cmd::files::make_deliverable,
            cmd::files::set_purpose,
            cmd::files::remove_file,
            cmd::files::open_file,
            cmd::files::read_file,
            cmd::files::reveal_file,
            cmd::repos::list_repos,
            cmd::repos::add_repo,
            cmd::repos::remove_repo,
            cmd::repos::link_repos,
            cmd::repos::unlink_repo,
            cmd::gitops::epic_repo_status,
            cmd::gitops::push_session,
            cmd::gitops::open_branch_on_github,
            cmd::agent::list_sessions,
            cmd::agent::create_session,
            cmd::agent::rename_session,
            cmd::agent::delete_session,
            cmd::agent::send_message,
            cmd::agent::stop_session,
            cmd::agent::set_session_mode,
            cmd::agent::answer_ask,
            cmd::term::term_open,
            cmd::term::term_write,
            cmd::term::term_resize,
            cmd::term::term_close,
            cmd::sync::sync_status,
            cmd::sync::sync_now,
            cmd::sync::connect_github,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ICM Epic");
}
