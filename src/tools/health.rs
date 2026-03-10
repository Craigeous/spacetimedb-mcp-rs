use reqwest::Method;
use rmcp::model::CallToolResult;

use crate::error::{api_error, status_error, text_result};
use crate::server::SpacetimeDbMcpServer;

pub async fn ping(server: &SpacetimeDbMcpServer) -> Result<CallToolResult, rmcp::ErrorData> {
    let response = match server.request(Method::GET, "/v1/ping").await.send().await {
        Ok(r) => r,
        Err(e) => return api_error(e),
    };

    let status = response.status();
    let body = response.text().await.unwrap_or_default();

    if !status.is_success() {
        return status_error(status, &body);
    }

    text_result(body)
}
