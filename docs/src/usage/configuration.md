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
| `language` | String | No | The stemmer language for this collection's search fields, so other forms of a word are found in a non-English collection. One of `arabic`, `danish`, `dutch`, `english`, `finnish`, `french`, `german`, `greek`, `hungarian`, `italian`, `norwegian`, `portuguese`, `romanian`, `russian`, `spanish`, `swedish`, `tamil`, `turkish`. An unknown value fails startup and names the allowed values (default: `english`) |
| `max_token_bytes` | Number | No | Token-length limit in UTF-8 bytes; tokens of this length or longer are not indexed or queried. `40`, tantivy's built-in `en_stem` value, is the default so English collections behave as before; scripts that encode words in two or three bytes per character (Russian, Greek, Tamil, and the rest) may need a larger value. `0` fails startup (default: `40`) |

`language` applies to the whole collection and every file in it, not per file or per word: put different languages in different collections when per-language stemming matters. `max_token_bytes` counts UTF-8 bytes, not characters, so a 23-character Russian word is 46 bytes. The full details are in the [RON schema](../reference/ron-schema.md).

`SimpleTokenizer` splits on combining marks, which limits Tamil: a word ending in the virama (`வீடுகள்`) is tokenized without that mark and is not stemmed.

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
