---
description: "Look up an MCP tool: every tool, its parameters and defaults, and the JSON it returns"
---

# Tools

## list_sections

List all collections and their sections with document counts and descriptions.

**Parameters:** None

**Returns:** JSON array of sections with `name`, `description`, `doc_count`, and `collection`.

## search

Full-text search across the knowledge base using BM25 ranking, over each
document's title, frontmatter `description` and `tags`, and body.

**Parameters:**

| Name | Type | Required | Description |
|------|------|----------|-------------|
| `query` | String | Yes | Search query. A page matches any of the words and ranks higher the more it matches. Supports phrases (`"exact match"`), field prefixes (`title:word`, `description:word`, `tags:word`, `body:word`; each reaches the matching field in every searched collection), `+word` to require a word, `-word` to exclude one, and `AND`, `OR` |
| `collection` | String | No | Filter by collection name |
| `scope` | String | No | Filter by section prefix |
| `max_results` | Number | No | Maximum results (default: 10) |

**Returns:** JSON with `query`, `total`, and `results` array. Each result has
`path`, `title`, `section`, `collection`, `score`, and `excerpt`.

## get_document

Retrieve a document by path or title. Content is read fresh from disk.

**Parameters:**

| Name | Type | Required | Description |
|------|------|----------|-------------|
| `path` | String | Yes | Document path or title |
| `collection` | String | No | Collection to look in. A path or title that matches more than one document is an error listing the matches: pass `collection` when they are in different collections, or the path when one collection repeats a title |

**Returns:** JSON with `path`, `title`, `tags`, `section`, `collection`, and `content`.

## kb_context

Token-efficient document briefing. Returns frontmatter metadata and first
paragraph summary without the full body.

Call this to survey relevance before using `get_document` for full content.
Saves 90%+ tokens on retrieval-heavy workflows.

**Parameters:**

| Name | Type | Required | Description |
|------|------|----------|-------------|
| `path` | String | Yes | Document path or title |
| `collection` | String | No | Collection to look in. A path or title that matches more than one document is an error listing the matches: pass `collection` when they are in different collections, or the path when one collection repeats a title |

**Returns:** JSON with `path`, `title`, `tags`, `section`, `collection`,
`frontmatter` (all fields), and `summary` (first paragraph).

## kb_write

Create a new document in a writable collection. Generates frontmatter with a
date-prefixed filename by default. Use `directory` to write into subdirectories
and `filename` to specify an exact name without date prefix.

**Parameters:**

| Name | Type | Required | Description |
|------|------|----------|-------------|
| `collection` | String | Yes | Target collection (must be writable) |
| `title` | String | Yes | Document title |
| `body` | String | Yes | Document body (markdown) |
| `tags` | List | No | Tags for frontmatter |
| `status` | String | No | Status field for frontmatter |
| `source` | String | No | Source field for frontmatter |
| `directory` | String | No | Subdirectory within collection (e.g. "concepts/memory"), a relative path: not absolute, no `..`. Created automatically. |
| `filename` | String | No | Exact filename (e.g. "cognitive-memory-model.md"), a plain file name: no path separators, not `.` or `..`. Skips date prefix when provided. |

**Returns:** JSON with `path`, `collection`, `title`, and `tags`.

**Errors:** Returns actionable error if collection is read-only, not found,
`directory` escapes the collection root (`..`, an absolute path, or a symlink
out of the collection), `filename` is not a plain file name, no free name is left (the name and its
`-2` to `-99` variants are taken), or the file would match the collection's
`exclude` patterns (it would never be indexed).

## kb_digest

Vault summary — shows collections, sections with topics, recent additions
(last 7 days), and thin sections (fewer than 2 documents). Use this to
understand what the knowledge base covers before searching.

**Parameters:**

| Name | Type | Required | Description |
|------|------|----------|-------------|
| `collection` | String | No | Filter to a specific collection |

**Returns:** JSON with `total_documents`, `total_sections`, and `collections`
array. Each collection has `name`, `doc_count`, `sections` (with topics and
gap hints), and `recent` additions.

## kb_query

Filter documents by frontmatter fields. Multiple filters combine with AND logic.
Returns document metadata without body content.

**Parameters:**

| Name | Type | Required | Description |
|------|------|----------|-------------|
| `tag` | String | No | Filter by tag |
| `status` | String | No | Filter by frontmatter status field |
| `created_after` | String | No | YYYY-MM-DD, returns docs created on or after |
| `collection` | String | No | Filter by collection name |
| `has_sources` | Boolean | No | Only docs with a sources field |

**Returns:** JSON with `total` and `documents` array. Each document has
`path`, `title`, `tags`, `section`, and `collection`.

## kb_export

Export vault as a single markdown document. Concatenates documents with
frontmatter headers, limited to `max_documents` to prevent unbounded output.

**Parameters:**

| Name | Type | Required | Description |
|------|------|----------|-------------|
| `collection` | String | No | Collection to export (default: all) |
| `max_documents` | Number | No | Maximum documents to include (default: 200) |

**Returns:** Concatenated markdown with document separators and frontmatter metadata.
Appends a truncation notice if the limit is hit.

## kb_health

Vault health diagnostics — checks document quality across collections. Flags
frontmatter that is not valid YAML, missing frontmatter dates, untagged docs,
stale content, stub documents,
orphaned notes (no inbound wiki-links), and broken wiki-links. Use `kb_digest`
for coverage overview, `kb_health` for quality issues.

**Parameters:**

| Name | Type | Required | Description |
|------|------|----------|-------------|
| `collection` | String | No | Filter to a specific collection |
| `stale_days` | Number | No | Days threshold for staleness (default: 90) |
| `min_words` | Number | No | Minimum word count for stub detection (default: 50) |

**Returns:** JSON with `total_documents_checked`, `total_issues`, and per-collection
arrays for each check: `malformed_frontmatter`, `missing_created`, `missing_updated`,
`no_tags`, `stale`, `stubs`, `orphans`, `broken_links`.

`malformed_frontmatter` lists each document whose `---` block does not parse
as YAML, with `path`, `title` and the parser's `error`; a common cause is an
unquoted value containing `: `. Such a document is indexed without its
frontmatter fields, and is not also listed under `missing_created`,
`missing_updated` or `no_tags`.

## reindex

Rescan every collection on disk and rebuild the in-memory search index.
`search` already rebuilds it when a collection's directory has files added
or removed, so `reindex` is needed after editing a file's content, or adding
one in a subdirectory, mid-session.

**Parameters:** None

**Returns:** Summary message with document and section counts.
