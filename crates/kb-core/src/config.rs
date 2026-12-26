//! Configuration loading and resolution.
//!
//! Separates raw RON config (relative paths, optional fields) from resolved
//! config (absolute paths, defaults applied). This two-phase approach lets
//! collection paths in the RON file be relative to the config file's location,
//! enabling the same binary to serve different projects via different configs.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::{Deserialize, Serialize};

use crate::search::{DEFAULT_MAX_TOKEN_BYTES, Language};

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
    /// The stemmer language for this collection's search fields. Kept raw so
    /// an unknown value can fail resolution with the collection's name and the
    /// allowed values, rather than as a RON parse error naming no collection.
    #[serde(default)]
    pub language: Option<String>,
    /// The long-token cutoff in UTF-8 bytes. Kept raw so `0` can fail
    /// resolution with the collection's name rather than silently indexing
    /// nothing, as tantivy's `RemoveLongFilter::limit(0)` would.
    #[serde(default)]
    pub max_token_bytes: Option<usize>,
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
    /// The stemmer language this collection's search fields use.
    pub language: Language,
    /// The token-length cutoff in UTF-8 bytes: tokens this many bytes long or
    /// longer are not indexed or queried.
    pub max_token_bytes: usize,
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
    /// Parse a RON config, with the `IMPLICIT_SOME` extension on.
    ///
    /// Without it RON requires the `Some(...)` wrapper on every `Option`
    /// field, which would make the optional collection fields read as
    /// `language: Some("russian")` rather than `language: "russian"`.
    /// The extension only affects values where serde expects an option, and
    /// every field before the optional ones is a plain type, so configs that
    /// parsed before still parse.
    ///
    /// # Errors
    ///
    /// The string is not valid RON for a `Config`.
    pub fn from_ron(ron: &str) -> Result<Self> {
        let options = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        options.from_str(ron).map_err(Into::into)
    }

    /// Resolve relative paths against the config file's parent directory.
    ///
    /// # Errors
    ///
    /// A collection's `exclude` pattern is not a valid glob, its `language`
    /// names no stemmer, or its `max_token_bytes` is `0`.
    pub fn resolve(self, config_dir: &Path) -> Result<ResolvedConfig> {
        let collections = self
            .collections
            .into_iter()
            .map(|c| {
                let path = config_dir.join(&c.path);
                let path = path.canonicalize().unwrap_or(path);
                let exclude =
                    Exclude::new(&c.exclude).with_context(|| format!("collection '{}'", c.name))?;
                let language = match c.language.as_deref() {
                    None => Language::English,
                    Some(name) => Language::parse(name).with_context(|| {
                        format!(
                            "collection '{}': unknown language '{name}'; allowed values: {}",
                            c.name,
                            Language::ALLOWED
                        )
                    })?,
                };
                let max_token_bytes = c.max_token_bytes.unwrap_or(DEFAULT_MAX_TOKEN_BYTES);
                if max_token_bytes == 0 {
                    bail!(
                        "collection '{}': max_token_bytes must be greater than 0",
                        c.name
                    );
                }
                Ok(ResolvedCollection {
                    name: c.name,
                    path,
                    description: c.description,
                    writable: c.writable,
                    sections: c.sections,
                    exclude,
                    language,
                    max_token_bytes,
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
/// or it has an invalid `exclude` pattern, `language` or `max_token_bytes`.
pub fn load_config(explicit_path: Option<&Path>) -> Result<ResolvedConfig> {
    let (config_path, config_dir) = find_config(explicit_path)?;
    let content = std::fs::read_to_string(&config_path)
        .with_context(|| format!("failed to read config: {}", config_path.display()))?;
    let config = Config::from_ron(&content)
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
        let config = Config::from_ron(
            r#"(cache_dir: "~/.cache/kb", index_names: Name, collections: [(name: "a", path: "a", description: "")])"#,
        )
        .unwrap();
        assert_eq!(config.collections.len(), 1);
    }

    #[test]
    fn a_collection_without_language_or_limit_gets_the_defaults() {
        let config =
            Config::from_ron(r#"(collections: [(name: "a", path: "a", description: "")])"#)
                .unwrap();
        let resolved = config.resolve(&std::env::temp_dir()).unwrap();
        assert_eq!(resolved.collections[0].language, Language::English);
        assert_eq!(
            resolved.collections[0].max_token_bytes,
            DEFAULT_MAX_TOKEN_BYTES
        );
    }

    #[test]
    fn language_and_limit_are_resolved() {
        let config = Config::from_ron(
            r#"(collections: [(name: "a", path: "a", description: "", language: "russian", max_token_bytes: 80)])"#,
        )
        .unwrap();
        let resolved = config.resolve(&std::env::temp_dir()).unwrap();
        assert_eq!(resolved.collections[0].language, Language::Russian);
        assert_eq!(resolved.collections[0].max_token_bytes, 80);
    }

    #[test]
    fn an_unknown_language_names_the_collection_and_the_allowed_values() {
        let config = Config::from_ron(
            r#"(collections: [(name: "ru", path: "ru", description: "", language: "klingon")])"#,
        )
        .unwrap();
        let err = format!("{:#}", config.resolve(&std::env::temp_dir()).unwrap_err());
        assert!(
            err.contains("collection 'ru'") && err.contains("klingon") && err.contains("russian"),
            "{err}"
        );
    }

    #[test]
    fn a_zero_token_limit_names_the_collection() {
        let config = Config::from_ron(
            r#"(collections: [(name: "a", path: "a", description: "", max_token_bytes: 0)])"#,
        )
        .unwrap();
        let err = format!("{:#}", config.resolve(&std::env::temp_dir()).unwrap_err());
        assert!(
            err.contains("collection 'a'") && err.contains("max_token_bytes"),
            "{err}"
        );
    }
}
