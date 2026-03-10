use reqwest::Method;
use rmcp::model::CallToolResult;
use rmcp::schemars;
use serde::Deserialize;

use crate::error::{api_error, json_result, status_error};
use crate::server::SpacetimeDbMcpServer;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExecuteSqlParams {
    /// Database name or database identity (hex string)
    pub name_or_identity: String,
    /// The SQL query to execute
    pub sql: String,
}

pub async fn execute_sql(
    server: &SpacetimeDbMcpServer,
    params: ExecuteSqlParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!("/v1/database/{}/sql", params.name_or_identity);
    let response = match server
        .request(Method::POST, &path).await
        .body(params.sql)
        .header("Content-Type", "text/plain")
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => return api_error(e),
    };

    let status = response.status();
    let body = response.text().await.unwrap_or_default();

    if !status.is_success() {
        return status_error(status, &body);
    }

    match serde_json::from_str::<serde_json::Value>(&body) {
        Ok(value) => json_result(&value),
        Err(_) => crate::error::text_result(body),
    }
}
