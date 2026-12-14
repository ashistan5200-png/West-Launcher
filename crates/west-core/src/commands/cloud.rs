//! West hesabı komutları (Supabase). Oturum anahtarları arayüze gönderilmez.
use crate::cloud::{self, SignupResult, Status, WestAccount};
use crate::error::Result;
use crate::state::AppState;

pub async fn west_status(state: &AppState) -> Result<Status> {
    Ok(cloud::status(&state.http, &state.paths.root).await)
}

pub async fn west_username_available(state: &AppState, username: String) -> Result<bool> {
    cloud::username_available(&state.http, username.trim()).await
}

pub async fn west_signup(state: &AppState, username: String, email: String, password: String) -> Result<SignupResult> {
    cloud::signup(&state.http, &state.paths.root, &username, &email, &password).await
}

pub async fn west_login(state: &AppState, email: String, password: String) -> Result<WestAccount> {
    cloud::login(&state.http, &state.paths.root, &email, &password).await
}

pub async fn west_logout(state: &AppState) -> Result<()> {
    cloud::logout(&state.http, &state.paths.root).await
}

pub async fn west_reset_password(state: &AppState, email: String) -> Result<()> {
    cloud::reset_password(&state.http, &email).await
}

pub async fn west_api(state: &AppState, method: String, path: String, query: Option<Vec<(String, String)>>, body: Option<serde_json::Value>, prefer: Option<String>) -> Result<serde_json::Value> {
    cloud::api(&state.http, &state.paths.root, &method, &path, &query.unwrap_or_default(), body, prefer.as_deref()).await
}

pub async fn west_upload(state: &AppState, path: String, folder: String) -> Result<String> {
    cloud::upload(&state.http, &state.paths.root, std::path::Path::new(&path), &folder).await
}
