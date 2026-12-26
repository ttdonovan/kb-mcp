//! kb-mcp — MCP stdio server for markdown knowledge bases.
//!
//! Runs as an MCP stdio server. MCP clients like Claude Code invoke this
//! binary with zero arguments. For CLI usage, use the `kb` binary instead.

mod server;
mod skill;
mod tools;

use rmcp::ServiceExt;
use rmcp::transport::io::stdio;

use crate::server::KbMcpServer;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The only flag; anything else starts the server, as MCP clients pass no arguments.
    if std::env::args()
        .nth(1)
        .is_some_and(|a| a == "--version" || a == "-V")
    {
        println!("kb-mcp {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    // MCP mode — stdout is the JSON-RPC transport, so all logs must go to stderr.
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    let ctx = kb_core::init(None)?;

    tracing::info!(
        "kb-mcp ready: {} documents across {} sections",
        ctx.index.documents.len(),
        ctx.index.sections.len()
    );

    let search_engine =
        kb_core::search::SearchEngine::build(&ctx.index.documents, &ctx.collections)?;
    let server = KbMcpServer::new(
        ctx.index,
        search_engine,
        ctx.collections,
        skill::ServedSkill::new()?,
    );
    let service = server.serve(stdio()).await?;
    service.waiting().await?;

    Ok(())
}
