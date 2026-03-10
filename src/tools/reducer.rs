use reqwest::Method;
use rmcp::model::CallToolResult;
use rmcp::schemars;
use serde::Deserialize;

use crate::error::{api_error, json_result, status_error};
use crate::server::SpacetimeDbMcpServer;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CallReducerParams {
    /// Database name or database identity (hex string)
    pub name_or_identity: String,
    /// Name of the reducer to call
    pub reducer: String,
    /// Arguments to pass to the reducer as a JSON value
    pub args: serde_json::Value,
}

pub async fn call_reducer(
    server: &SpacetimeDbMcpServer,
    params: CallReducerParams,
) -> Result<CallToolResult, rmcp::ErrorData> {
    let path = format!(
        "/v1/database/{}/call/{}",
        params.name_or_identity, params.reducer
    );
    let response = match server
        .request(Method::POST, &path).await
        .json(&params.args)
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

    if body.is_empty() {
        return crate::error::text_result(format!("Reducer '{}' called successfully", params.reducer));
    }

    match serde_json::from_str::<serde_json::Value>(&body) {
        Ok(value) => json_result(&value),
        Err(_) => crate::error::text_result(body),
    }
}
