use rmcp::model::CallToolResult;

use crate::server::KbMcpServer;

pub fn router() -> rmcp::handler::server::router::tool::ToolRouter<KbMcpServer> {
    KbMcpServer::reindex_router()
}

#[rmcp::tool_router(router = reindex_router)]
impl KbMcpServer {
    #[rmcp::tool(
        name = "reindex",
        description = "Rescan every collection on disk and rebuild the search index. Use this after editing documents mid-session; added or removed files are picked up on their own."
    )]
    pub(crate) async fn reindex(&self) -> Result<CallToolResult, rmcp::ErrorData> {
        let new_index = kb_core::index::Index::build(&self.collections);
        let doc_count = new_index.documents.len();
        let section_count = new_index.sections.len();

        let mut index = self.index.write().await;
        if let Err(e) = self
            .search_engine
            .rebuild(&new_index.documents, &self.collections)
        {
            return Ok(CallToolResult::error(vec![
                rmcp::model::ContentBlock::text(format!(
                    "Failed to rebuild the search index: {e:#}"
                )),
            ]));
        }
        *index = new_index;
        drop(index);

        let msg = format!("Reindexed {doc_count} documents across {section_count} sections");
        Ok(CallToolResult::success(vec![
            rmcp::model::ContentBlock::text(msg),
        ]))
    }
}
