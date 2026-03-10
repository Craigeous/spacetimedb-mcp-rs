use reqwest::Method;
use rmcp::model::CallToolResult;
use rmcp::schemars;
use serde::Deserialize;

use crate::error::{api_error, json_result, status_error};
use crate::server::SpacetimeDbMcpServer;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EnergyParams {
    /// The SpacetimeDB identity (hex string)
    pub identity: String,
}

pub async fn get_energy_balance(
    server: &SpacetimeDbMcpServer,
    params: EnergyParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!("/v1/energy/{}", params.identity);
    let response = match server.request(Method::GET, &path).await.send().await {
        Ok(r) => r,
        Err(e) => return api_error(e),
    };

    let status = response.status();
    let body = response.text().await.unwrap_or_default();

    if !status.is_success() {
        return status_error(status, &body);
    }

    let value: serde_json::Value = serde_json::from_str(&body).map_err(|e| {
        rmcp::ErrorData::internal_error(format!("Failed to parse response: {e}"), None)
    })?;
    json_result(&value)
}
