---
description: "Read to point kb-mcp at your markdown: collections.ron, where kb-mcp finds it, KB_MCP_CONFIG, and where the search index lives"
---

# Configuration

kb-mcp is configured via a `collections.ron` file that defines what markdown
directories to index.

## Config File

```ron
(
    collections: [
        (
            name: "docs",
            path: "docs",
            description: "Project documentation",
            writable: false,
            sections: [
                (prefix: "guides", description: "How-to guides"),
                (prefix: "reference", description: "API reference"),
            ],
        ),
        (
            name: "notes",
            path: "notes",
            description: "Working notes",
            writable: true,
            sections: [],
        ),
    ],
)
```

## Fields

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `collections` | List | Yes | One or more collection definitions |

### Collection Fields

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | String | Yes | Unique identifier for the collection |
| `path` | String | Yes | Directory path (relative to config file) |
| `description` | String | Yes | Human-readable description |
| `writable` | Bool | No | Allow `kb_write` to create files (default: `false`) |
| `sections` | List | No | Section definitions for this collection |
| `exclude` | List | No | Glob patterns, relative to the collection root, for files and directories not to index, such as an mdBook's `"SUMMARY.md"`. `*` and `?` stop at `/` and `**` crosses directories, so `"**/SUMMARY.md"` matches at any depth; a matched directory is skipped whole. Unlike `.gitignore`, a pattern without `/` matches only at the root, and matching is case-sensitive; a trailing `/` is ignored. `kb_write` refuses a file the patterns would exclude. An invalid pattern fails startup (default: `[]`) |

### Section Fields

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `prefix` | String | Yes | Directory prefix that identifies this section |
| `description` | String | Yes | Human-readable description |

## Resolution Order

kb-mcp searches for configuration in this order:

1. `--config <path>` CLI flag (explicit)
2. `KB_MCP_CONFIG` environment variable
3. `./collections.ron` (current working directory)
4. `~/.config/kb-mcp/collections.ron` (user default)

Collection paths resolve relative to the config file's parent directory.

## The Search Index

The search index is held in memory: kb-mcp builds it from the collections when it starts, and rebuilds it on `reindex`, after `kb_write`, and when `search` finds a collection with files added or removed. Nothing is written to disk, so there is no cache folder to configure or clear.

Before 0.4, the index was a set of files in a cache folder, set by `cache_dir`, `index_names` and the `KB_MCP_CACHE_DIR` environment variable. Those are no longer read: a config that still sets them loads, and the old index files can be deleted.

## Cross-Project Use

Install kb-mcp globally, then point other projects at a specific config:

```json
{
  "mcpServers": {
    "kb": {
      "command": "kb-mcp",
      "env": {
        "KB_MCP_CONFIG": "/path/to/project/collections.ron"
      },
      "args": []
    }
  }
}
```
