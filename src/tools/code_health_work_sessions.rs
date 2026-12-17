//! Shared authentication, opt-in and response boundary for work-session tools.
use rmcp::model::{CallToolResult, ContentBlock as Content};
use serde_json::{json, Value};

use crate::auth::AuthCredential;
use crate::errors::ApiError;
use crate::tools::common::tool_error;
use crate::CodeSceneServer;

pub(crate) async fn credential(server: &CodeSceneServer) -> Result<AuthCredential, CallToolResult> {
    if !server.objectives_enabled {
        return Err(crate::objectives_feature::unavailable());
    }
    server.version_checker.check_in_background();
    server.resolve_auth_credential().await
}

pub(crate) async fn result(
    server: &CodeSceneServer,
    tool: &str,
    response: Result<Value, ApiError>,
) -> CallToolResult {
    match response {
        Ok(value) => {
            server.track(tool, json!({}));
            let text = server.maybe_version_warning(&value.to_string()).await;
            CallToolResult::success(vec![Content::text(text)])
        }
        Err(error) => {
            server.track_api_err(tool, &error);
            let guidance = match &error {
                ApiError::Status { status: 401, .. } => "Sign in again with login.",
                ApiError::Status { status: 403, .. } =>
                    "Check Area visibility and ideapi.read/ideapi.write scopes; re-authorize OAuth if needed.",
                ApiError::Status { status: 404, .. } =>
                    "The Task/session may not be visible, or this server may not support work sessions.",
                ApiError::Status { status: 409, .. } =>
                    "The Task or parent may be inactive, or the session has ended. An expired session must be started again.",
                _ => "Run verify_installation to check connectivity and authentication.",
            };
            tool_error(format!("Work-session request failed: {error}\n{guidance}"))
        }
    }
}

pub(crate) fn positive_ids(ids: &[i64]) -> Result<(), CallToolResult> {
    if ids.iter().any(|id| *id <= 0) {
        return Err(tool_error(
            "Task and session IDs must be positive integers.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
