//! Core library for kb-mcp — types, configuration, indexing, search, and formatting.
//!
//! This crate contains all shared logic used by both the CLI (`kb`) and the
//! MCP server (`kb-mcp`). It has zero dependency on `rmcp`, `schemars`, or
//! `clap` — those belong in the binary crates that provide the transport layer.

pub mod config;
pub mod format;
pub mod index;
pub mod query;
pub mod search;
pub mod skill;
pub mod types;
pub mod write;

use std::path::Path;

use anyhow::Result;

use crate::config::{ResolvedCollection, ResolvedConfig};
use crate::index::Index;

/// Bundled application state from initialization.
///
/// Returns owned values so each binary can wrap them as needed:
/// the CLI uses them directly, the MCP server wraps in Arc/RwLock.
pub struct AppContext {
    pub index: Index,
    pub collections: Vec<ResolvedCollection>,
}

/// Load the config and scan the collections.
///
/// The search index is left to the caller (`SearchEngine::build`): only
/// search needs it, and on a large
/// knowledge base it costs several times the scan, which a CLI command that
/// reads one document should not pay on every run.
///
/// # Errors
///
/// No config file is found, or it cannot be read or parsed.
pub fn init(config_path: Option<&Path>) -> Result<AppContext> {
    let ResolvedConfig { collections } = config::load_config(config_path)?;
    let index = Index::build(&collections);

    Ok(AppContext { index, collections })
}
