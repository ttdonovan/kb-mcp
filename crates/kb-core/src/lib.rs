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
pub mod types;
pub mod write;

use std::path::Path;

use anyhow::Result;

use crate::config::{ResolvedCollection, ResolvedConfig};
use crate::index::Index;
use crate::search::SearchEngine;

/// Bundled application state from initialization.
///
/// Returns owned values so each binary can wrap them as needed:
/// the CLI uses them directly, the MCP server wraps in Arc/RwLock.
pub struct AppContext {
    pub index: Index,
    pub search_engine: SearchEngine,
    pub collections: Vec<ResolvedCollection>,
}

/// Initialize the full application: load config, scan the collections, and
/// build the search index.
///
/// # Errors
///
/// No config file is found, it cannot be read or parsed, or the search index
/// cannot be built.
pub fn init(config_path: Option<&Path>) -> Result<AppContext> {
    let ResolvedConfig { collections } = config::load_config(config_path)?;
    let index = Index::build(&collections);
    let search_engine = SearchEngine::build(&index.documents)?;

    Ok(AppContext {
        index,
        search_engine,
        collections,
    })
}
