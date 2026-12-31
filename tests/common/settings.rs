use axum::http::StatusCode;
use reqwest::Client;
use serde_json::Value;

use crate::common::{
    ServerProcess,
    http::{get_json, post_json_status},
};

pub async fn get_settings(client: &Client, server: &ServerProcess) -> Value {
    get_json(client, &server.url("/api/settings")).await
}

pub async fn post_settings(client: &Client, server: &ServerProcess, settings: &Value) {
    let status = post_json_status(client, &server.url("/api/settings"), settings).await;
    assert_eq!(status, StatusCode::OK, "POST /api/settings");
}

pub async fn update_settings<F>(client: &Client, server: &ServerProcess, mutate: F) -> Value
where
    F: FnOnce(&mut Value),
{
    let mut settings = get_settings(client, server).await;
    mutate(&mut settings);
    post_settings(client, server, &settings).await;
    settings
}
