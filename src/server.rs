use std::sync::Arc;
use reqwest::{Client, Method, RequestBuilder};
use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ServerCapabilities, ServerInfo},
    tool, tool_handler, tool_router,
};

use crate::tools;

#[derive(Clone)]
pub struct SpacetimeDbMcpServer {
    client: Arc<Client>,
    base_url: String,
    token: Option<String>,
    #[allow(dead_code)]
    tool_router: ToolRouter<Self>,
}

impl SpacetimeDbMcpServer {
    /// Build a RequestBuilder with base_url + path, attaching Bearer token if present.
    pub fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self.client.request(method, &url);
        if let Some(ref token) = self.token {
            req = req.bearer_auth(token);
        }
        req
    }

}

#[tool_router]
impl SpacetimeDbMcpServer {
    pub fn from_env() -> anyhow::Result<Self> {
        let base_url = std::env::var("SPACETIMEDB_URL")
            .map_err(|_| anyhow::anyhow!("SPACETIMEDB_URL environment variable not set"))?;
        // Strip trailing slash for consistent URL building
        let base_url = base_url.trim_end_matches('/').to_string();
        let token = std::env::var("SPACETIMEDB_TOKEN").ok();
        let client = Arc::new(Client::new());
        Ok(Self {
            client,
            base_url,
            token,
            tool_router: Self::tool_router(),
        })
    }

    // ========================
    // HEALTH
    // ========================

    #[tool(description = "Ping the SpacetimeDB instance to check connectivity")]
    async fn ping(&self) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::health::ping(self).await
    }

    // ========================
    // IDENTITY
    // ========================

    #[tool(description = "Create a new SpacetimeDB identity and receive an auth token")]
    async fn create_identity(&self) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::identity::create_identity(self).await
    }

    #[tool(description = "Verify that a SpacetimeDB identity is valid")]
    async fn verify_identity(
        &self,
        Parameters(params): Parameters<tools::identity::IdentityParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::identity::verify_identity(self, params).await
    }

    #[tool(description = "List all databases owned by a SpacetimeDB identity")]
    async fn list_identity_databases(
        &self,
        Parameters(params): Parameters<tools::identity::IdentityParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::identity::list_identity_databases(self, params).await
    }

    // ========================
    // DATABASE
    // ========================

    #[tool(description = "Get information about a SpacetimeDB database by name or identity")]
    async fn get_database(
        &self,
        Parameters(params): Parameters<tools::database::DatabaseParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::database::get_database(self, params).await
    }

    #[tool(description = "Delete a SpacetimeDB database by name or identity")]
    async fn delete_database(
        &self,
        Parameters(params): Parameters<tools::database::DatabaseParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::database::delete_database(self, params).await
    }

    #[tool(description = "Get DNS names for a SpacetimeDB database")]
    async fn get_database_names(
        &self,
        Parameters(params): Parameters<tools::database::DatabaseParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::database::get_database_names(self, params).await
    }

    #[tool(description = "Add a DNS name to a SpacetimeDB database")]
    async fn add_database_name(
        &self,
        Parameters(params): Parameters<tools::database::AddDatabaseNameParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::database::add_database_name(self, params).await
    }

    #[tool(description = "Set (replace) all DNS names for a SpacetimeDB database")]
    async fn set_database_names(
        &self,
        Parameters(params): Parameters<tools::database::SetDatabaseNamesParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::database::set_database_names(self, params).await
    }

    #[tool(description = "Resolve a database name or identity to its database identity")]
    async fn resolve_database_identity(
        &self,
        Parameters(params): Parameters<tools::database::DatabaseParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::database::resolve_database_identity(self, params).await
    }

    #[tool(description = "Get the schema of a SpacetimeDB database (tables, reducers, types)")]
    async fn get_database_schema(
        &self,
        Parameters(params): Parameters<tools::database::DatabaseParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::database::get_database_schema(self, params).await
    }

    #[tool(description = "Get recent log lines from a SpacetimeDB database")]
    async fn get_database_logs(
        &self,
        Parameters(params): Parameters<tools::database::GetDatabaseLogsParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::database::get_database_logs(self, params).await
    }

    // ========================
    // SQL
    // ========================

    #[tool(description = "Execute a SQL query against a SpacetimeDB database")]
    async fn execute_sql(
        &self,
        Parameters(params): Parameters<tools::sql::ExecuteSqlParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::sql::execute_sql(self, params).await
    }

    // ========================
    // REDUCER
    // ========================

    #[tool(description = "Call a reducer (stored procedure) on a SpacetimeDB database")]
    async fn call_reducer(
        &self,
        Parameters(params): Parameters<tools::reducer::CallReducerParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::reducer::call_reducer(self, params).await
    }

    // ========================
    // ENERGY
    // ========================

    #[tool(description = "Get the energy balance for a SpacetimeDB identity")]
    async fn get_energy_balance(
        &self,
        Parameters(params): Parameters<tools::energy::EnergyParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        tools::energy::get_energy_balance(self, params).await
    }
}

#[tool_handler]
impl ServerHandler for SpacetimeDbMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "SpacetimeDB MCP Server: Interact with a SpacetimeDB instance. \
                 Use ping to check connectivity, execute_sql to query databases, \
                 get_database_schema to explore table structures, and call_reducer \
                 to invoke stored procedures. Database parameters accept either a \
                 database name or a database identity hex string."
                    .into(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            server_info: rmcp::model::Implementation::from_build_env(),
            ..Default::default()
        }
    }
}
