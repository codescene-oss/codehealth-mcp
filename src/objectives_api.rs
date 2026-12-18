//! Objectives live on the reborn API, not the legacy Cloud API host.
use serde_json::Value;

use crate::auth::AuthCredential;
use crate::errors::ApiError;
use crate::http::{HttpClient, HttpRequest, Method};

fn api_root(credential: &AuthCredential) -> Result<String, ApiError> {
    let root = credential
        .web_root()
        .map(|root| format!("{}/api", root.trim_end_matches('/')))
        .unwrap_or_else(|| {
            std::env::var("CS_CLOUD_REBORN_API_URL")
                .unwrap_or_else(|_| "https://codescene.io/api".into())
        });
    crate::config::require_https("Objectives API URL", &root).map_err(ApiError::Transport)?;
    let url = reqwest::Url::parse(&root).map_err(|e| ApiError::Transport(e.to_string()))?;
    if !matches!(url.scheme(), "https" | "http") || url.host_str().is_none() {
        return Err(ApiError::Transport("Invalid Objectives API URL".into()));
    }
    Ok(root.trim_end_matches('/').to_string())
}

pub(crate) async fn request(
    client: &dyn HttpClient,
    credential: &AuthCredential,
    method: Method,
    endpoint: &str,
) -> Result<Value, ApiError> {
    let mut headers = crate::api_client::build_api_headers(credential.access_token());
    let body = if method == Method::Get {
        None
    } else {
        headers.insert("Content-Type".into(), "application/json".into());
        Some("{}".into())
    };
    let response = client
        .send(HttpRequest {
            method,
            url: format!("{}/{endpoint}", api_root(credential)?),
            headers,
            body,
            timeout_secs: 15,
        })
        .await
        .map_err(ApiError::Transport)?;
    let value = crate::api_client::parse_api_response(response)?;
    if !value.is_object() {
        return Err(ApiError::Transport(
            "Expected a JSON object from the Objectives API".into(),
        ));
    }
    Ok(value)
}
