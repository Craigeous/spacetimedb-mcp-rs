use reqwest::StatusCode;
use rmcp::model::{CallToolResult, Content};

/// Convert a reqwest error into an MCP tool result with error text.
/// Returns as a successful tool result so the LLM can read and reason about the error.
pub fn api_error(err: reqwest::Error) -> Result<CallToolResult, rmcp::ErrorData> {
    let msg = format!("SpacetimeDB API error: {err}");
    tracing::warn!("{msg}");
    Ok(CallToolResult::error(vec![Content::text(msg)]))
}

/// Convert a non-2xx HTTP status into an MCP tool result with the response body.
pub fn status_error(status: StatusCode, body: &str) -> Result<CallToolResult, rmcp::ErrorData> {
    let msg = format!("SpacetimeDB API returned {status}: {body}");
    tracing::warn!("{msg}");
    Ok(CallToolResult::error(vec![Content::text(msg)]))
}

/// Create a successful tool result containing pretty-printed JSON.
pub fn json_result<T: serde::Serialize>(value: &T) -> Result<CallToolResult, rmcp::ErrorData> {
    let json = serde_json::to_string_pretty(value).map_err(|e| {
        rmcp::ErrorData::internal_error(format!("JSON serialization error: {e}"), None)
    })?;
    Ok(CallToolResult::success(vec![Content::text(json)]))
}

/// Create a successful tool result with a plain text message.
pub fn text_result(msg: impl Into<String>) -> Result<CallToolResult, rmcp::ErrorData> {
    Ok(CallToolResult::success(vec![Content::text(msg)]))
}
