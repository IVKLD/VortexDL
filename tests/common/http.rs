use std::time::Duration;

use axum::http::StatusCode;
use reqwest::{Client, Response};
use serde_json::Value;

#[allow(dead_code)] // Used by the e2e binary only.
pub fn test_client() -> Client {
    test_client_with_timeout(Duration::from_secs(10))
}

pub fn test_client_with_timeout(timeout: Duration) -> Client {
    Client::builder()
        .timeout(timeout)
        .build()
        .expect("build reqwest client")
}

pub async fn get_response(client: &Client, url: &str) -> Response {
    client
        .get(url)
        .send()
        .await
        .unwrap_or_else(|e| panic!("GET {url}: {e}"))
}

#[allow(dead_code)] // Used by the e2e binary only.
pub async fn get_raw(client: &Client, url: &str, range: Option<&str>) -> Response {
    let mut request = client.get(url);
    if let Some(range) = range {
        request = request.header("Range", range);
    }
    request
        .send()
        .await
        .unwrap_or_else(|e| panic!("GET {url}: {e}"))
}

pub async fn get_json(client: &Client, url: &str) -> Value {
    get_response(client, url)
        .await
        .error_for_status()
        .unwrap_or_else(|e| panic!("GET {url} status: {e}"))
        .json()
        .await
        .unwrap_or_else(|e| panic!("GET {url} json: {e}"))
}

#[allow(dead_code)] // Used by the e2e binary only.
pub async fn get_status(client: &Client, url: &str) -> StatusCode {
    get_response(client, url).await.status()
}

pub async fn post_response(client: &Client, url: &str) -> Response {
    client
        .post(url)
        .send()
        .await
        .unwrap_or_else(|e| panic!("POST {url}: {e}"))
}

pub async fn post_json_response(client: &Client, url: &str, body: &Value) -> Response {
    client
        .post(url)
        .json(body)
        .send()
        .await
        .unwrap_or_else(|e| panic!("POST {url}: {e}"))
}

pub async fn post_status(client: &Client, url: &str) -> StatusCode {
    post_response(client, url).await.status()
}

#[allow(dead_code)] // Used by the e2e binary only.
pub async fn post_json_status(client: &Client, url: &str, body: &Value) -> StatusCode {
    post_json_response(client, url, body).await.status()
}

#[allow(dead_code)] // Used by the library_sync binary only.
pub async fn post_empty_json(client: &Client, url: &str) -> Value {
    post_response(client, url)
        .await
        .error_for_status()
        .unwrap_or_else(|e| panic!("POST {url} status: {e}"))
        .json()
        .await
        .unwrap_or_else(|e| panic!("POST {url} json: {e}"))
}

#[allow(dead_code)] // Used by the library_sync binary only.
pub async fn post_json(client: &Client, url: &str, body: &Value) -> Value {
    post_json_response(client, url, body)
        .await
        .error_for_status()
        .unwrap_or_else(|e| panic!("POST {url} status: {e}"))
        .json()
        .await
        .unwrap_or_else(|e| panic!("POST {url} json: {e}"))
}
