//! The `search` skill: how an agent uses kb-mcp's tools.
//!
//! It is built into the binaries, so the MCP server (over the Skills
//! extension) and `kb skill` hand out the same bytes, and a release cannot
//! ship a skill describing different tools. A skill's folder must be named
//! after it, so the file lives in `skills/search/`.

use anyhow::{Context, Result};
use serde::Deserialize;

pub const NAME: &str = "search";
pub const SKILL_MD: &str = include_str!("../skills/search/SKILL.md");
pub const URI: &str = "skill://search/SKILL.md";

#[derive(Debug, Deserialize)]
pub struct Frontmatter {
    pub name: String,
    pub description: String,
}

/// The skill's `name` and `description`, which a client lists before it
/// reads the file.
///
/// # Errors
///
/// Fails if `SKILL.md` has no frontmatter block or it lacks `name` or
/// `description`, which a test rules out for the file built in.
pub fn frontmatter() -> Result<Frontmatter> {
    let yaml = SKILL_MD
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map(|(yaml, _)| yaml)
        .context("SKILL.md has no frontmatter block")?;
    serde_yaml::from_str(yaml).context("parsing SKILL.md's frontmatter")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frontmatter_names_the_skill_after_its_folder() {
        let frontmatter = frontmatter().unwrap();
        assert_eq!(frontmatter.name, NAME);
        assert!(URI.ends_with(&format!("/{NAME}/SKILL.md")));
        assert!(!frontmatter.description.is_empty());
    }
}
