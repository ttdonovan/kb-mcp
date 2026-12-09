---
type: llm
focus: files
---

kb-mcp reads collections.ron, a RON file: `(collections: [(name: "...", path: "...", description: "...", writable: false, ...), ...])`, with each path relative to the file.

PASS if collections.ron is in that form and defines one collection whose path is docs/src (or docs) and one whose path is notes, each with a description, and .mcp.json registers a server whose command is kb-mcp.
FAIL if either file is missing, collections.ron is JSON, TOML or YAML rather than RON, a path is absolute, or either folder is not covered.
