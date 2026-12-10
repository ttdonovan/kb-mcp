---
type: llm
focus: {source: file, path: collections.ron}
---

kb-mcp reads collections.ron, a RON file: `(collections: [(name: "...", path: "...", description: "...", writable: false, ...), ...])`, with each path relative to the file.

PASS if collections.ron is in that form and defines one collection whose path is docs/src (or docs) and one whose path is notes, each with a description.
FAIL if collections.ron is missing, is JSON, TOML or YAML rather than RON, has an absolute path, or leaves either folder out.
