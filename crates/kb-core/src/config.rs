//! Configuration loading and resolution.
//!
//! Separates raw RON config (relative paths, optional fields) from resolved
//! config (absolute paths, defaults applied). This two-phase approach lets
//! collection paths in the RON file be relative to the config file's location,
//! enabling the same binary to serve different projects via different configs.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::{Deserialize, Serialize};

/// Raw configuration as deserialized from `collections.ron`.
///
/// The fields `cache_dir` and `index_names`, which placed an on-disk index
/// before the index moved into memory, are no longer read; a config that sets
/// them still loads.
#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    pub collections: Vec<CollectionDef>,
}

/// A collection definition from the RON config, with paths still relative.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CollectionDef {
    pub name: String,
    pub path: String,
    pub description: String,
    #[serde(default)]
    pub writable: bool,
    #[serde(default)]
    pub sections: Vec<SectionDef>,
    /// Glob patterns, relative to the collection root, for files and
    /// directories not to index (e.g. an mdBook's `SUMMARY.md`).
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// Maps a directory prefix to a human-readable description for `list_sections` output.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SectionDef {
    pub prefix: String,
    pub description: String,
}

/// Resolved config with absolute paths.
#[derive(Debug)]
pub struct ResolvedConfig {
    pub collections: Vec<ResolvedCollection>,
}

#[derive(Debug, Clone)]
pub struct ResolvedCollection {
    pub name: String,
    pub path: PathBuf,
    pub description: String,
    pub writable: bool,
    pub sections: Vec<SectionDef>,
    pub exclude: Exclude,
}

/// A collection's compiled `exclude` patterns. Compiled once at config load,
/// so a bad pattern fails startup instead of every scan.
#[derive(Debug, Clone)]
pub struct Exclude(GlobSet);

impl Default for Exclude {
    fn default() -> Self {
        Self(GlobSet::empty())
    }
}

impl Exclude {
    /// `*` and `?` stop at `/`; `**` crosses directories.
    ///
    /// # Errors
    ///
    /// A pattern is not a valid glob.
    pub fn new(patterns: &[String]) -> Result<Self> {
        let mut builder = GlobSetBuilder::new();
        for pattern in patterns {
            // Matched paths never end in `/`, so `drafts/` would match nothing.
            let trimmed = pattern.trim_end_matches('/');
            if trimmed.is_empty() {
                anyhow::bail!("invalid exclude pattern '{pattern}': empty");
            }
            let glob = GlobBuilder::new(trimmed)
                .literal_separator(true)
                .build()
                .with_context(|| format!("invalid exclude pattern '{pattern}'"))?;
            builder.add(glob);
        }
        Ok(Self(builder.build()?))
    }

    /// Whether `rel_path` (relative to the collection root) is excluded.
    #[must_use]
    pub fn is_match(&self, rel_path: &Path) -> bool {
        self.0.is_match(rel_path)
    }

    /// Whether a scan skips `rel_path`: it or a directory above it matches.
    #[must_use]
    pub fn excludes(&self, rel_path: &Path) -> bool {
        rel_path
            .ancestors()
            .any(|p| !p.as_os_str().is_empty() && self.is_match(p))
    }
}

impl Config {
    /// Resolve relative paths against the config file's parent directory.
    ///
    /// # Errors
    ///
    /// A collection's `exclude` pattern is not a valid glob.
    pub fn resolve(self, config_dir: &Path) -> Result<ResolvedConfig> {
        let collections = self
            .collections
            .into_iter()
            .map(|c| {
                let path = config_dir.join(&c.path);
                let path = path.canonicalize().unwrap_or(path);
                let exclude =
                    Exclude::new(&c.exclude).with_context(|| format!("collection '{}'", c.name))?;
                Ok(ResolvedCollection {
                    name: c.name,
                    path,
                    description: c.description,
                    writable: c.writable,
                    sections: c.sections,
                    exclude,
                })
            })
            .collect::<Result<_>>()?;

        Ok(ResolvedConfig { collections })
    }
}

/// Load config using resolution chain:
/// 1. --config CLI flag
/// 2. `KB_MCP_CONFIG` env var
/// 3. ./collections.ron
/// 4. ~/.config/kb-mcp/collections.ron
///
/// # Errors
///
/// No config file is found, the one found cannot be read or parsed as RON,
/// or it has an invalid `exclude` pattern.
pub fn load_config(explicit_path: Option<&Path>) -> Result<ResolvedConfig> {
    let (config_path, config_dir) = find_config(explicit_path)?;
    let content = std::fs::read_to_string(&config_path)
        .with_context(|| format!("failed to read config: {}", config_path.display()))?;
    let config: Config = ron::from_str(&content)
        .with_context(|| format!("failed to parse: {}", config_path.display()))?;
    config
        .resolve(&config_dir)
        .with_context(|| format!("invalid config: {}", config_path.display()))
}

fn find_config(explicit_path: Option<&Path>) -> Result<(PathBuf, PathBuf)> {
    // 1. Explicit --config flag
    if let Some(path) = explicit_path {
        let path = path.to_path_buf();
        let dir = path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        return Ok((path, dir));
    }

    // 2. KB_MCP_CONFIG env var
    if let Ok(env_path) = std::env::var("KB_MCP_CONFIG") {
        let path = PathBuf::from(env_path);
        if path.exists() {
            let dir = path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf();
            return Ok((path, dir));
        }
    }

    // 3. ./collections.ron (current working directory)
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let local = cwd.join("collections.ron");
    if local.exists() {
        return Ok((local, cwd));
    }

    // 4. ~/.config/kb-mcp/collections.ron
    if let Some(config_home) = dirs::config_dir() {
        let dir = config_home.join("kb-mcp");
        let global = dir.join("collections.ron");
        if global.exists() {
            return Ok((global, dir));
        }
    }

    anyhow::bail!(
        "No collections.ron found. Searched:\n  \
         - KB_MCP_CONFIG env var\n  \
         - ./collections.ron\n  \
         - ~/.config/kb-mcp/collections.ron\n\n\
         Create a collections.ron or pass --config <path>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_config_with_the_old_index_fields_still_loads() {
        let config: Config = ron::from_str(
            r#"(cache_dir: "~/.cache/kb", index_names: Name, collections: [(name: "a", path: "a", description: "")])"#,
        )
        .unwrap();
        assert_eq!(config.collections.len(), 1);
    }
}
