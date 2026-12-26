---
name: setup
description: Set kb-mcp up for a project - install kb and kb-mcp, write collections.ron, register the server in .mcp.json - or find why a kb-mcp setup finds no documents. Use when asked to set up kb-mcp or a searchable markdown knowledge base for agents.
---

# Setting up kb-mcp

kb-mcp indexes markdown folders ("collections", defined in `collections.ron`) into a BM25 search index and serves them over MCP. The `kb` CLI has a command for every tool, with the same JSON output. The full docs are the book: https://ttdonovan.github.io/kb-mcp/

How to use the tools once it runs is a skill the server serves itself, `search`: Claude Code lists it as `<server>:search`, such as `kb:search` for the entry below. `kb skill` prints it.

1. Install `kb` and `kb-mcp`. Prebuilt binaries (Linux x86_64/arm64, macOS arm64/x86_64) with `SHA256SUMS` and build provenance are on each release: https://github.com/ttdonovan/kb-mcp/releases. Verify a download with `gh attestation verify <file> --repo ttdonovan/kb-mcp`. Or build from a tag: `cargo install --locked --git https://github.com/ttdonovan/kb-mcp --tag vX.Y.Z kb-cli kb-mcp-server`.
2. Write `collections.ron` at the project root. Each collection has a `name`, a `path` (relative to the config file), a `description`, `writable`, optional `language` (the stemmer language for search, so other forms of a word are found in a non-English collection; default `english`, the allowed values are in the RON schema), optional `max_token_bytes` (the token-length limit in UTF-8 bytes; tokens this length or longer are dropped; default 40) and optional `sections` (a directory prefix with a description) and optional `exclude` (globs not to index, such as an mdBook's `SUMMARY.md`). Start from the example: https://github.com/ttdonovan/kb-mcp/blob/main/collections.example.ron. Every field: https://ttdonovan.github.io/kb-mcp/reference/ron-schema.html
3. Register the server in the project's `.mcp.json`:

   ```json
   { "mcpServers": { "kb": { "command": "kb-mcp", "args": [] } } }
   ```

4. Check it with the CLI from the project root: `kb list-sections`, then `kb search --query "<words>"`.

kb-mcp finds its config by `KB_MCP_CONFIG`, then `./collections.ron` in the directory it starts in, then `~/.config/kb-mcp/collections.ron`; `kb` also takes `--config` first. To serve one knowledge base to several projects, set `KB_MCP_CONFIG` in the `env` of each `.mcp.json` entry.

## Gotchas

- The search index is in memory, built at start: nothing to clear. Since 0.4, `cache_dir`, `index_names` and `KB_MCP_CACHE_DIR` are ignored, and an old index folder can be deleted.
- Frontmatter is YAML: quote a value that contains `: ` (`title: "Setup: first steps"`), or the whole block is ignored. `kb_health` lists such documents under `malformed_frontmatter`.
- `language` is a property of the whole collection, not of a file or word: a mixed-language page is stemmed once, in its collection's language, so keep files in different languages in different collections when per-language stemming matters.
- `max_token_bytes` counts UTF-8 bytes, not characters: a 23-character Russian word is 46 bytes, so the default 40 drops it.
- `collections.ron` is often gitignored, as it holds local paths; commit an example beside it.
