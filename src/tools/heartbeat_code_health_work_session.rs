use rmcp::model::CallToolResult;
use rmcp::ErrorData;

use crate::http::Method;
use crate::tools::{code_health_work_sessions as sessions, HeartbeatWorkSessionParam};
use crate::CodeSceneServer;

pub(crate) async fn handle(
    server: &CodeSceneServer,
    params: HeartbeatWorkSessionParam,
) -> Result<CallToolResult, ErrorData> {
    let credential = match sessions::credential(server).await {
        Ok(value) => value,
        Err(result) => return Ok(result),
    };
    if let Err(result) = sessions::positive_ids(&[params.task_id, params.session_id]) {
        return Ok(result);
    }
    let response = crate::objectives_api::request(
        &*server.http_client,
        &credential,
        Method::Put,
        &format!(
            "goals/{}/work-sessions/{}/heartbeat",
            params.task_id, params.session_id
        ),
    )
    .await;
    Ok(sessions::result(server, "heartbeat-code-health-work-session", response).await)
}
