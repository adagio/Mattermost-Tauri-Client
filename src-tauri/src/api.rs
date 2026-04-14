use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub nickname: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponse {
    pub user: User,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub display_name: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    #[serde(default)]
    pub team_id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub channel_type: String, // O=public, P=private, D=direct, G=group
    #[serde(default)]
    pub header: String,
    #[serde(default)]
    pub purpose: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelWithMeta {
    pub channel: Channel,
    pub msg_count: i64,
    pub mention_count: i64,
    pub display_name: String, // resolved name for DMs
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelMember {
    pub channel_id: String,
    pub msg_count: i64,
    pub mention_count: i64,
    pub mention_count_root: i64,
}

pub struct MattermostClient {
    pub http: Client,
    pub server_url: String,
    pub token: String,
    pub user_id: String,
}

impl MattermostClient {
    pub fn new() -> Self {
        Self {
            http: Client::new(),
            server_url: String::new(),
            token: String::new(),
            user_id: String::new(),
        }
    }

    fn api_url(&self, path: &str) -> String {
        format!("{}/api/v4{}", self.server_url, path)
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        let resp = self
            .http
            .get(self.api_url(path))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|e| format!("Request error: {}", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("API error ({}): {}", status, body));
        }

        resp.json().await.map_err(|e| format!("Parse error: {}", e))
    }

    pub fn set_auth(&mut self, server_url: &str, token: &str, user_id: &str) {
        self.server_url = server_url.trim_end_matches('/').to_string();
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }

    pub async fn login(
        &mut self,
        server_url: &str,
        login_id: &str,
        password: &str,
    ) -> Result<LoginResponse, String> {
        let url = format!("{}/api/v4/users/login", server_url.trim_end_matches('/'));

        let resp = self
            .http
            .post(&url)
            .json(&serde_json::json!({
                "login_id": login_id,
                "password": password
            }))
            .send()
            .await
            .map_err(|e| format!("Connection error: {}", e))?;

        let token = resp
            .headers()
            .get("token")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .ok_or_else(|| "No token in response".to_string())?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("Login failed ({}): {}", status, body));
        }

        let user: User = resp.json().await.map_err(|e| format!("Parse error: {}", e))?;

        self.set_auth(server_url, &token, &user.id);

        Ok(LoginResponse { user, token })
    }

    pub async fn get_teams(&self) -> Result<Vec<Team>, String> {
        self.get("/users/me/teams").await
    }

    pub async fn get_channels(&self, team_id: &str) -> Result<Vec<Channel>, String> {
        self.get(&format!("/users/me/teams/{}/channels", team_id)).await
    }

    pub async fn get_user(&self, user_id: &str) -> Result<User, String> {
        self.get(&format!("/users/{}", user_id)).await
    }

    async fn post_json<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<T, String> {
        let resp = self
            .http
            .post(self.api_url(path))
            .bearer_auth(&self.token)
            .json(body)
            .send()
            .await
            .map_err(|e| format!("Request error: {}", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("API error ({}): {}", status, body));
        }

        resp.json().await.map_err(|e| format!("Parse error: {}", e))
    }

    pub async fn get_users_by_ids(&self, ids: &[String]) -> Result<Vec<User>, String> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        self.post_json("/users/ids", &serde_json::json!(ids)).await
    }

    pub async fn get_posts(
        &self,
        channel_id: &str,
        page: i32,
        per_page: i32,
    ) -> Result<PostsResponse, String> {
        let raw: serde_json::Value = self
            .get(&format!(
                "/channels/{}/posts?page={}&per_page={}",
                channel_id, page, per_page
            ))
            .await?;

        let order = raw["order"]
            .as_array()
            .ok_or("Invalid posts response")?;

        let posts_map = raw["posts"]
            .as_object()
            .ok_or("Invalid posts response")?;

        // Collect unique user IDs
        let user_ids: Vec<String> = posts_map
            .values()
            .filter_map(|p| p["user_id"].as_str().map(|s| s.to_string()))
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();

        // Batch fetch users
        let users = self.get_users_by_ids(&user_ids).await.unwrap_or_default();
        let user_map: std::collections::HashMap<&str, &User> =
            users.iter().map(|u| (u.id.as_str(), u)).collect();

        // Build posts in order (order is newest-first, we reverse for display)
        let mut posts: Vec<PostWithAuthor> = Vec::new();
        for post_id in order.iter().rev() {
            let post_id = post_id.as_str().unwrap_or_default();
            if let Some(post_val) = posts_map.get(post_id) {
                if let Ok(post) = serde_json::from_value::<Post>(post_val.clone()) {
                    let author = user_map
                        .get(post.user_id.as_str())
                        .map(|u| {
                            if !u.nickname.is_empty() {
                                u.nickname.clone()
                            } else if !u.first_name.is_empty() {
                                format!("{} {}", u.first_name, u.last_name)
                                    .trim()
                                    .to_string()
                            } else {
                                u.username.clone()
                            }
                        })
                        .unwrap_or_else(|| "Unknown".to_string());

                    posts.push(PostWithAuthor { post, author });
                }
            }
        }

        let has_more = order.len() as i32 >= per_page;

        Ok(PostsResponse { posts, has_more })
    }

    pub async fn send_post(
        &self,
        channel_id: &str,
        message: &str,
        root_id: Option<&str>,
    ) -> Result<Post, String> {
        let mut body = serde_json::json!({
            "channel_id": channel_id,
            "message": message
        });
        if let Some(rid) = root_id {
            body["root_id"] = serde_json::Value::String(rid.to_string());
        }
        self.post_json("/posts", &body).await
    }

    pub fn ws_url(&self) -> String {
        let base = self
            .server_url
            .replace("https://", "wss://")
            .replace("http://", "ws://");
        format!("{}/api/v4/websocket", base)
    }

    pub async fn verify_token(&self) -> Result<User, String> {
        self.get("/users/me").await
    }

    pub async fn get_channels_simple(
        &self,
        team_id: &str,
    ) -> Result<Vec<ChannelWithMeta>, String> {
        let channels: Vec<Channel> = self.get_channels(team_id).await?;

        // Collect user IDs from DM/GM channels for batch resolution
        let mut dm_user_ids: Vec<String> = Vec::new();
        for ch in &channels {
            if ch.channel_type == "D" {
                if let Some(other_id) = ch.name.split("__").find(|id| *id != self.user_id) {
                    dm_user_ids.push(other_id.to_string());
                }
            }
        }
        dm_user_ids.dedup();

        // Batch fetch all DM users at once
        let users = self.get_users_by_ids(&dm_user_ids).await.unwrap_or_default();
        let user_map: std::collections::HashMap<&str, &User> =
            users.iter().map(|u| (u.id.as_str(), u)).collect();

        let result = channels
            .into_iter()
            .map(|ch| {
                let display_name = if ch.channel_type == "D" {
                    let other_id = ch
                        .name
                        .split("__")
                        .find(|id| *id != self.user_id)
                        .unwrap_or(&ch.name);
                    user_map
                        .get(other_id)
                        .map(|u| {
                            if !u.nickname.is_empty() {
                                u.nickname.clone()
                            } else if !u.first_name.is_empty() {
                                format!("{} {}", u.first_name, u.last_name)
                                    .trim()
                                    .to_string()
                            } else {
                                u.username.clone()
                            }
                        })
                        .unwrap_or_else(|| ch.name.clone())
                } else if ch.display_name.is_empty() {
                    ch.name.clone()
                } else {
                    ch.display_name.clone()
                };
                ChannelWithMeta {
                    channel: ch,
                    msg_count: 0,
                    mention_count: 0,
                    display_name,
                }
            })
            .collect();

        Ok(result)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Post {
    pub id: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub channel_id: String,
    #[serde(default)]
    pub create_at: i64,
    #[serde(default)]
    pub update_at: i64,
    #[serde(default)]
    pub root_id: String, // non-empty = reply in thread
    #[serde(rename = "type", default)]
    pub post_type: String, // empty = normal, "system_*" = system message
    #[serde(default)]
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostWithAuthor {
    pub post: Post,
    pub author: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostsResponse {
    pub posts: Vec<PostWithAuthor>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    pub server_url: String,
    pub token: String,
    pub user: User,
}

impl SavedSession {
    fn file_path() -> PathBuf {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("MattermostTauriClient");
        std::fs::create_dir_all(&dir).ok();
        dir.join("session.json")
    }

    pub fn save(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(Self::file_path(), json).map_err(|e| e.to_string())
    }

    pub fn load() -> Option<SavedSession> {
        let data = std::fs::read_to_string(Self::file_path()).ok()?;
        serde_json::from_str(&data).ok()
    }

    pub fn delete() {
        std::fs::remove_file(Self::file_path()).ok();
    }
}

pub struct AppState {
    pub client: Mutex<MattermostClient>,
}
