mod api;
mod commands;
mod websocket;

use api::{AppState, MattermostClient};
use tokio::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            client: Mutex::new(MattermostClient::new()),
        })
        .invoke_handler(tauri::generate_handler![
            commands::restore_session,
            commands::get_saved_server_url,
            commands::save_session,
            commands::login,
            commands::start_sso_login,
            commands::get_teams,
            commands::get_channels,
            commands::get_posts,
            commands::send_post,
            commands::connect_ws,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
