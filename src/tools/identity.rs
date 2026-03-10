use reqwest::Method;
use rmcp::model::CallToolResult;
use rmcp::schemars;
use serde::Deserialize;

use crate::error::{api_error, json_result, status_error};
use crate::server::SpacetimeDbMcpServer;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct IdentityParams {
    /// The SpacetimeDB identity (hex string)
    pub identity: String,
}

pub async fn create_identity(
    server: &SpacetimeDbMcpServer,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let response = match server.request(Method::POST, "/v1/identity").await.send().await {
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

pub async fn verify_identity(
    server: &SpacetimeDbMcpServer,
    params: IdentityParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!("/v1/identity/{}/verify", params.identity);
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

pub async fn list_identity_databases(
    server: &SpacetimeDbMcpServer,
    params: IdentityParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!("/v1/identity/{}/databases", params.identity);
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
