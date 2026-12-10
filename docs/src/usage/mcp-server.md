---
description: "Read to run kb-mcp as an MCP server for an agent: registering it in .mcp.json and what happens at startup"
---

# MCP Server

kb-mcp runs as an MCP server when invoked with no arguments. It communicates
over stdio using the JSON-RPC protocol.

## Registration

Add to your project's `.mcp.json`:

```json
{
  "mcpServers": {
    "kb": {
      "command": "kb-mcp",
      "args": []
    }
  }
}
```

The binary must be in your `PATH` (install via `just install-server` or
`cargo install --path crates/kb-mcp-server`).

## Startup

On startup, kb-mcp:

1. Loads `collections.ron` (see [Configuration](configuration.md))
2. Scans all collection directories for `.md` files
3. Builds the BM25 search index in memory
4. Starts the MCP stdio transport

Logs go to stderr. Startup typically takes <1s for ~200 documents.

## Agent Workflow

A typical agent session:

1. Call `list_sections` to see what's available
2. Call `search` to find relevant documents
3. Call `kb_context` on promising results to scan frontmatter + summary
4. Call `get_document` only on documents worth reading in full
5. Call `kb_write` to capture new knowledge (writable collections only)
6. Call `reindex` after editing a file mid-session

## The search skill

kb-mcp serves this workflow as a skill, `search`, through MCP's [Skills extension](https://modelcontextprotocol.io/extensions/skills/overview) (SEP-2640), so a client that connects to the server can load it with no plugin installed. The server declares the `resources` capability and the `io.modelcontextprotocol/skills` extension, lists the skill with `skills/list` and `skills/get` at `skill://search/SKILL.md`, with that one file's SHA-256 digest and size, and serves the file with `resources/read`. An unknown skill or file is error `-32602`.

The file is built into the binary, so it always describes the tools of the server that serves it; `kb skill` prints the same bytes. Claude Code (v2.1.331 or later, in public beta) lists it as `<server>:search`, after the key the server is registered under, such as `kb:search`, and loads it when a task needs it; it is not loaded in `claude -p` runs. A client without the extension ignores it and still has the server's instructions.
