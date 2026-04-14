use futures_util::{SinkExt, StreamExt};
use tauri::{AppHandle, Emitter};
use tokio_tungstenite::{connect_async, tungstenite::Message};

pub async fn connect(app: AppHandle, ws_url: String, token: String) {
    let (ws_stream, _) = match connect_async(&ws_url).await {
        Ok(conn) => conn,
        Err(e) => {
            eprintln!("WebSocket connection failed: {}", e);
            return;
        }
    };

    let (mut write, mut read) = ws_stream.split();

    // Authenticate
    let auth = serde_json::json!({
        "seq": 1,
        "action": "authentication_challenge",
        "data": { "token": token }
    });
    if let Err(e) = write.send(Message::Text(auth.to_string().into())).await {
        eprintln!("WebSocket auth failed: {}", e);
        return;
    }

    println!("WebSocket connected");

    while let Some(msg) = read.next().await {
        let msg = match msg {
            Ok(Message::Text(t)) => t,
            Ok(Message::Ping(_)) => continue,
            Ok(Message::Close(_)) => {
                println!("WebSocket closed by server");
                break;
            }
            Err(e) => {
                eprintln!("WebSocket error: {}", e);
                break;
            }
            _ => continue,
        };

        let data: serde_json::Value = match serde_json::from_str(&msg) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let event = data["event"].as_str().unwrap_or_default();

        match event {
            "posted" => {
                // data.data.post is a JSON string containing the post
                if let Some(post_str) = data["data"]["post"].as_str() {
                    if let Ok(post) = serde_json::from_str::<serde_json::Value>(post_str) {
                        let _ = app.emit("ws-new-post", &post);
                    }
                }
            }
            "post_edited" => {
                if let Some(post_str) = data["data"]["post"].as_str() {
                    if let Ok(post) = serde_json::from_str::<serde_json::Value>(post_str) {
                        let _ = app.emit("ws-post-edited", &post);
                    }
                }
            }
            "post_deleted" => {
                if let Some(post_str) = data["data"]["post"].as_str() {
                    if let Ok(post) = serde_json::from_str::<serde_json::Value>(post_str) {
                        let _ = app.emit("ws-post-deleted", &post);
                    }
                }
            }
            _ => {} // ignore other events for now
        }
    }
}
