use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::KbMcpServer;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchParams {
    /// Search query: words (a page matching more of them ranks higher), phrases ("exact match"), +word to require one, -word to exclude one, and AND, OR.
    pub query: String,
    /// Optional collection filter (e.g. "vault", "skills")
    #[serde(default)]
    pub collection: Option<String>,
    /// Optional section scope filter (e.g. "runtimes", "concepts")
    #[serde(default)]
    pub scope: Option<String>,
    /// Maximum number of results to return (default: 10)
    #[serde(default = "default_max_results")]
    pub max_results: usize,
}

const fn default_max_results() -> usize {
    10
}

pub fn router() -> rmcp::handler::server::router::tool::ToolRouter<KbMcpServer> {
    KbMcpServer::search_router()
}

#[rmcp::tool_router(router = search_router)]
impl KbMcpServer {
    #[rmcp::tool(
        name = "search",
        description = "Full-text search across the knowledge base. Uses BM25 ranking with stemming. A page matches any of the words and ranks higher the more it matches, so a question in plain words works. Supports phrases (\"exact match\"), field prefixes (title:, description:, tags:, body:; each reaches the matching field in every searched collection), +word to require a word, -word to exclude one, and AND, OR. Returns ranked results with excerpts. Filter by collection name or section scope. Automatically detects and re-syncs stale collections."
    )]
    pub(crate) async fn search(
        &self,
        Parameters(params): Parameters<SearchParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        self.auto_reindex_stale_collections().await;

        let index = self.index.read().await;
        let results = self.search_engine.search(
            &index.documents,
            &params.query,
            params.collection.as_deref(),
            params.scope.as_deref(),
            params.max_results,
        );

        let json = kb_core::format::format_search(&params.query, &results, &index.documents);
        drop(index);
        Ok(CallToolResult::success(vec![
            rmcp::model::ContentBlock::text(json),
        ]))
    }
}
