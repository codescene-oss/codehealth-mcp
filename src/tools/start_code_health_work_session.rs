use rmcp::model::CallToolResult;
use rmcp::ErrorData;

use crate::http::Method;
use crate::tools::{code_health_work_sessions as sessions, StartWorkSessionParam};
use crate::CodeSceneServer;

pub(crate) async fn handle(
    server: &CodeSceneServer,
    params: StartWorkSessionParam,
) -> Result<CallToolResult, ErrorData> {
    let credential = match sessions::credential(server).await {
        Ok(value) => value,
        Err(result) => return Ok(result),
    };
    if let Err(result) = sessions::positive_ids(&[params.task_id]) {
        return Ok(result);
    }
    let response = crate::objectives_api::request(
        &*server.http_client,
        &credential,
        Method::Post,
        &format!("goals/{}/work-sessions", params.task_id),
    )
    .await;
    Ok(sessions::result(server, "start-code-health-work-session", response).await)
}
