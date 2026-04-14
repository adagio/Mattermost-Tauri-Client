use crate::api::{
    AppState, ChannelWithMeta, LoginResponse, MattermostClient, Post, PostsResponse, SavedSession,
    Team,
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

#[tauri::command]
pub async fn restore_session(state: State<'_, AppState>) -> Result<LoginResponse, String> {
    let session = SavedSession::load().ok_or("No saved session")?;

    let mut client = state.client.lock().await;
    client.set_auth(&session.server_url, &session.token, &session.user.id);

    let user = client.verify_token().await.map_err(|_| {
        SavedSession::delete();
        "Session expired".to_string()
    })?;

    Ok(LoginResponse {
        user,
        token: session.token,
    })
}

#[tauri::command]
pub async fn get_saved_server_url() -> Result<String, String> {
    SavedSession::load()
        .map(|s| s.server_url)
        .ok_or("No saved session".to_string())
}

#[tauri::command]
pub async fn save_session(
    _state: State<'_, AppState>,
    server_url: String,
    token: String,
    user: serde_json::Value,
) -> Result<(), String> {
    let user: crate::api::User =
        serde_json::from_value(user).map_err(|e| format!("Invalid user: {}", e))?;
    let session = SavedSession {
        server_url,
        token,
        user,
    };
    session.save()
}

#[tauri::command]
pub async fn login(
    state: State<'_, AppState>,
    server_url: String,
    login_id: String,
    password: String,
) -> Result<LoginResponse, String> {
    let mut client = state.client.lock().await;
    client.login(&server_url, &login_id, &password).await
}

#[tauri::command]
pub async fn get_teams(state: State<'_, AppState>) -> Result<Vec<Team>, String> {
    let client = state.client.lock().await;
    client.get_teams().await
}

#[tauri::command]
pub async fn get_channels(
    state: State<'_, AppState>,
    team_id: String,
) -> Result<Vec<ChannelWithMeta>, String> {
    let client = state.client.lock().await;
    client.get_channels_simple(&team_id).await
}

#[tauri::command]
pub async fn get_posts(
    state: State<'_, AppState>,
    channel_id: String,
    page: Option<i32>,
) -> Result<PostsResponse, String> {
    let client = state.client.lock().await;
    client.get_posts(&channel_id, page.unwrap_or(0), 30).await
}

#[tauri::command]
pub async fn send_post(
    state: State<'_, AppState>,
    channel_id: String,
    message: String,
    root_id: Option<String>,
) -> Result<Post, String> {
    let client = state.client.lock().await;
    client
        .send_post(&channel_id, &message, root_id.as_deref())
        .await
}

#[tauri::command]
pub async fn connect_ws(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let client = state.client.lock().await;
    let ws_url = client.ws_url();
    let token = client.token.clone();
    drop(client);

    tokio::spawn(crate::websocket::connect(app, ws_url, token));

    Ok(())
}

#[tauri::command]
pub async fn start_sso_login(app: AppHandle, server_url: String) -> Result<(), String> {
    let server = server_url.trim_end_matches('/').to_string();
    let login_url = format!("{}/login", &server);

    let js_init = format!(
        r#"
        (function() {{
            const SERVER = '{}';
            const check = setInterval(() => {{
                if (!window.location.href.startsWith(SERVER)) return;
                if (window.location.pathname === '/login') return;

                const match = document.cookie.match(/MMAUTHTOKEN=([^;]+)/);
                if (!match) return;

                clearInterval(check);
                fetch(SERVER + '/api/v4/users/me', {{ credentials: 'include' }})
                    .then(r => r.json())
                    .then(user => {{
                        document.title = 'AUTH_COMPLETE::' + JSON.stringify({{
                            token: match[1],
                            user: user
                        }});
                    }})
                    .catch(() => {{}});
            }}, 1000);
        }})();
        "#,
        server
    );

    let parsed_url: url::Url = login_url.parse().map_err(|e: url::ParseError| e.to_string())?;

    let _sso_window = WebviewWindowBuilder::new(
        &app,
        "sso-login",
        WebviewUrl::External(parsed_url),
    )
    .title("Mattermost - Sign In")
    .inner_size(900.0, 700.0)
    .initialization_script(&js_init)
    .build()
    .map_err(|e| e.to_string())?;

    let app_clone = app.clone();
    let server_clone = server.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;

            let win: WebviewWindow = match app_clone.get_webview_window("sso-login") {
                Some(w) => w,
                None => break,
            };

            let title: String = match win.title() {
                Ok(t) => t,
                Err(_) => continue,
            };

            if let Some(json_str) = title.strip_prefix("AUTH_COMPLETE::") {
                if let Ok(data) = serde_json::from_str::<serde_json::Value>(json_str) {
                    let token = data["token"].as_str().unwrap_or_default();
                    let user_id = data["user"]["id"].as_str().unwrap_or_default();

                    let state: State<'_, AppState> = app_clone.state::<AppState>();
                    let mut client: tokio::sync::MutexGuard<'_, MattermostClient> =
                        state.client.lock().await;
                    client.set_auth(&server_clone, token, user_id);
                    drop(client);

                    let _ = app_clone.emit("sso-login-complete", &data);
                    let _ = win.close();
                    break;
                }
            }
        }
    });

    Ok(())
}
