use rmcp::model::CallToolResult;
use rmcp::ErrorData;

use crate::http::Method;
use crate::tools::{code_health_work_sessions as sessions, ListWorkSessionsParam};
use crate::CodeSceneServer;

pub(crate) async fn handle(
    server: &CodeSceneServer,
    params: ListWorkSessionsParam,
) -> Result<CallToolResult, ErrorData> {
    let credential = match sessions::credential(server).await {
        Ok(value) => value,
        Err(result) => return Ok(result),
    };
    if params.task_ids.is_empty() || params.task_ids.len() > 100 {
        return Ok(crate::tools::common::tool_error(
            "Provide 1 to 100 task_ids.",
        ));
    }
    if let Err(result) = sessions::positive_ids(&params.task_ids) {
        return Ok(result);
    }
    let query = params
        .task_ids
        .iter()
        .map(|id| format!("goalId={id}"))
        .collect::<Vec<_>>()
        .join("&");
    let response = crate::objectives_api::request(
        &*server.http_client,
        &credential,
        Method::Get,
        &format!("goal-work-sessions?{query}"),
    )
    .await;
    Ok(sessions::result(server, "list-code-health-work-sessions", response).await)
}
