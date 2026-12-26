---
name: search
description: Find and read notes in this markdown knowledge base through kb-mcp's tools (search, kb_context, get_document, kb_write and the rest). Use when a question may be answered from the knowledge base, or to add a note to it.
---

# Searching the knowledge base

kb-mcp serves markdown folders ("collections") with a BM25 search index. Read cheaply first, and in full only what matters:

1. `kb_digest` or `list_sections` to see what the knowledge base covers, once per task.
2. `search` with the words a note would contain. A page matches any of the words and ranks higher the more it has, so a plain question works; `"exact phrase"` matches a phrase, `+word` requires a word and `-word` excludes one. `title:`, `description:`, `tags:` and `body:` restrict a term or phrase to that field in every searched collection. The title, the frontmatter `description` and `tags`, and the body are all searched. Narrow with `collection` or `scope` (a section prefix). Try synonyms if the first query misses.
3. Each result has an excerpt around the best match: often enough to answer. `kb_context` on a promising result, with its `path` and `collection`, gives its frontmatter and first paragraph for a fraction of the tokens.
4. `get_document` (with `path` and `collection`) only for the notes you need whole. It reads from disk, so it is always current.

- `kb_query` filters by frontmatter (tag, status, created date, has sources) without a query.
- `kb_health` lists quality problems: frontmatter that is not valid YAML (its fields are then ignored), missing dates or tags, stale notes, stubs, orphans, broken wiki-links.
- `kb_export` concatenates a collection into one markdown document, capped by `max_documents`.
- `kb_write` creates a note, only in a collection with `writable: true`; others return an error. A file name already in use gets a numeric suffix (`-2`, `-3`).
- `search` notices files added or removed at a collection's top level. After editing a page, or adding one in a subfolder, call `reindex`, or the old text is still what is found.

Tool parameters: https://ttdonovan.github.io/kb-mcp/reference/tools.html
