---
description: "Look up a collections.ron field: the full schema with every field, its default, and the Rust types it deserializes into"
---

# RON Schema

The full `collections.ron` schema with all fields:

```ron
(
    collections: [
        (
            // Unique name — used in search filters and kb_write target
            name: "vault",

            // Path to markdown directory
            // Relative to this config file's location
            path: "ai-vault",

            // Description shown in list_sections output
            description: "Primary knowledge vault",

            // Allow kb_write to create files here
            // Default: false
            writable: false,

            // Section definitions — map directory prefixes to descriptions
            // Documents in subdirectories matching a prefix get that section's description
            // Sections without definitions still appear, just without descriptions
            sections: [
                (prefix: "concepts", description: "Cross-cutting concepts"),
                (prefix: "guides", description: "How-to guides"),
            ],

            // Files and directories not to index, as globs relative to the collection root
            // * and ? stop at /; ** crosses directories; a matched directory is skipped whole
            // Case-sensitive; a trailing / is ignored; kb_write refuses an excluded file
            // An invalid pattern fails startup
            // Default: []
            exclude: ["SUMMARY.md", "**/drafts"],

            // Stemmer language for this collection's search fields
            // One of: arabic, danish, dutch, english, finnish, french, german, greek,
            // hungarian, italian, norwegian, portuguese, romanian, russian, spanish,
            // swedish, tamil, turkish
            // Default: english
            language: "russian",

            // Token-length limit, in UTF-8 bytes
            // Tokens of this length or longer are dropped
            // The default is tantivy's built-in en_stem value, so English collections
            // behave as before; scripts that encode words in two or three bytes per
            // character (russian, greek, tamil, ...) may need a larger value
            // Default: 40
            max_token_bytes: 80,
        ),
    ],
)
```

## Rust Types

The RON file deserializes into these Rust types:

```rust
struct Config {
    collections: Vec<Collection>,
}

struct Collection {
    name: String,
    path: String,
    description: String,
    writable: bool,        // default: false
    sections: Vec<Section>, // default: []
    exclude: Vec<String>,   // default: []
    language: Language,     // default: Language::English
    max_token_bytes: usize, // default: 40
}

struct Section {
    prefix: String,
    description: String,
}
```

An unknown `language` value fails startup, naming the allowed values; so does `max_token_bytes: 0`.

`language` applies to the whole collection and every file in it, not per file or per word. A page that mixes languages is stemmed once, in its collection's language: a Russian page's English `backups` is found by the query `backups` (the same lowercased token) but not by `backup`, while an English collection beside it finds `backup`. Put different languages in different collections when per-language stemming matters.

`SimpleTokenizer` splits on combining marks, which limits Tamil: a word ending in the virama (`வீடுகள்`) is tokenized without that mark and is not stemmed.

`max_token_bytes` counts UTF-8 bytes, not characters: a 23-character Russian word is 46 bytes, so it needs `max_token_bytes` above 40 even though it is below 40 characters.
