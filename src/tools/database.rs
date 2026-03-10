use reqwest::Method;
use rmcp::model::CallToolResult;
use rmcp::schemars;
use serde::Deserialize;

use crate::error::{api_error, json_result, status_error, text_result};
use crate::server::SpacetimeDbMcpServer;

// -- shared params --

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DatabaseParams {
    /// Database name or database identity (hex string)
    pub name_or_identity: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AddDatabaseNameParams {
    /// Database name or database identity (hex string)
    pub name_or_identity: String,
    /// The DNS name to add
    pub name: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SetDatabaseNamesParams {
    /// Database name or database identity (hex string)
    pub name_or_identity: String,
    /// The complete list of DNS names to set
    pub names: Vec<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetDatabaseLogsParams {
    /// Database name or database identity (hex string)
    pub name_or_identity: String,
    /// Number of log lines to retrieve (optional)
    pub num_lines: Option<u32>,
}

// -- helpers --

fn db_path(name_or_identity: &str) -> String {
    format!("/v1/database/{}", name_or_identity)
}

/// Send a request that returns JSON and parse it as a generic Value.
async fn json_request(
    server: &SpacetimeDbMcpServer,
    method: Method,
    path: &str,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let response = match server.request(method, path).await.send().await {
        Ok(r) => r,
        Err(e) => return api_error(e),
    };

    let status = response.status();
    let body = response.text().await.unwrap_or_default();

    if !status.is_success() {
        return status_error(status, &body);
    }

    // Try to parse as JSON; if it fails, return raw text
    match serde_json::from_str::<serde_json::Value>(&body) {
        Ok(value) => json_result(&value),
        Err(_) => text_result(body),
    }
}

// -- get_database --

pub async fn get_database(
    server: &SpacetimeDbMcpServer,
    params: DatabaseParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = db_path(&params.name_or_identity);
    json_request(server, Method::GET, &path).await
}

// -- delete_database --

pub async fn delete_database(
    server: &SpacetimeDbMcpServer,
    params: DatabaseParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = db_path(&params.name_or_identity);
    let response = match server.request(Method::DELETE, &path).await.send().await {
        Ok(r) => r,
        Err(e) => return api_error(e),
    };

    let status = response.status();
    let body = response.text().await.unwrap_or_default();

    if !status.is_success() {
        return status_error(status, &body);
    }

    text_result(format!("Database '{}' deleted", params.name_or_identity))
}

// -- get_database_names --

pub async fn get_database_names(
    server: &SpacetimeDbMcpServer,
    params: DatabaseParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!("{}/names", db_path(&params.name_or_identity));
    json_request(server, Method::GET, &path).await
}

// -- add_database_name --

pub async fn add_database_name(
    server: &SpacetimeDbMcpServer,
    params: AddDatabaseNameParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!("{}/names", db_path(&params.name_or_identity));
    let response = match server
        .request(Method::POST, &path).await
        .json(&serde_json::json!({ "name": params.name }))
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

    text_result(format!("Name '{}' added to database", params.name))
}

// -- set_database_names --

pub async fn set_database_names(
    server: &SpacetimeDbMcpServer,
    params: SetDatabaseNamesParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!("{}/names", db_path(&params.name_or_identity));
    let response = match server
        .request(Method::PUT, &path).await
        .json(&params.names)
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

    text_result(format!("Database names set to: {:?}", params.names))
}

// -- resolve_database_identity --

pub async fn resolve_database_identity(
    server: &SpacetimeDbMcpServer,
    params: DatabaseParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!("{}/identity", db_path(&params.name_or_identity));
    json_request(server, Method::GET, &path).await
}

// -- get_database_schema --

pub async fn get_database_schema(
    server: &SpacetimeDbMcpServer,
    params: DatabaseParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!("{}/schema?version=10", db_path(&params.name_or_identity));
    json_request(server, Method::GET, &path).await
}

// -- get_database_logs --

pub async fn get_database_logs(
    server: &SpacetimeDbMcpServer,
    params: GetDatabaseLogsParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let mut path = format!("{}/logs", db_path(&params.name_or_identity));
    if let Some(num_lines) = params.num_lines {
        path.push_str(&format!("?num_lines={}", num_lines));
    }

    let response = match server.request(Method::GET, &path).await.send().await {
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
