//! Collections are stemmed in their own language, so another form of a word is
//! found in a non-English collection (issue #60), while an English collection
//! beside it keeps tantivy's `en_stem` behavior.

#![expect(
    clippy::unwrap_used,
    reason = "a test: a failed setup step should fail it"
)]

use std::path::PathBuf;

use kb_core::config::Config;
use kb_core::index::Index;
use kb_core::search::{Language, SearchEngine};

/// A Russian collection with a mixed-language page and an English one beside it.
fn language_fixture(test_name: &str) -> (PathBuf, Index, Vec<kb_core::config::ResolvedCollection>) {
    let root = std::env::temp_dir().join(format!("kb-mcp-stemming-{test_name}"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("ru")).unwrap();
    std::fs::create_dir_all(root.join("en")).unwrap();
    std::fs::write(
        root.join("ru/kopii.md"),
        "# Резервные копии\n\nВ статье говорится о копии данных и backups.\n",
    )
    .unwrap();
    std::fs::write(
        root.join("en/backups.md"),
        "# Backups\n\nRestore data from backups.\n",
    )
    .unwrap();

    let config = Config::from_ron(
        r#"(
            collections: [
                (name: "ru", path: "ru", description: "Russian", language: "russian"),
                (name: "en", path: "en", description: "English"),
            ],
        )"#,
    )
    .unwrap();
    let resolved = config.resolve(&root).unwrap();
    let index = Index::build(&resolved.collections);
    (root, index, resolved.collections)
}

/// The collections a query's paths land in.
fn result_paths(
    index: &Index,
    engine: &SearchEngine,
    query: &str,
    collection: Option<&str>,
) -> Vec<String> {
    engine
        .search(&index.documents, query, collection, None, 10)
        .iter()
        .filter_map(|result| index.documents.get(result.doc_index))
        .map(|doc| doc.path.clone())
        .collect()
}

#[test]
fn a_russian_form_is_found_and_the_english_collection_stems_as_before() {
    let (root, index, collections) = language_fixture("forms");
    let engine = SearchEngine::build(&index.documents, &collections).unwrap();

    let paths = result_paths(&index, &engine, "копия", None);
    assert_eq!(paths, ["kopii.md"], "копия finds a page with копии");

    let paths = result_paths(&index, &engine, "backup", None);
    assert_eq!(paths, ["backups.md"], "backup stems to backups");

    std::fs::remove_dir_all(&root).ok();
}

/// A token that the default analyzer drops becomes searchable once a
/// collection raises the limit, while a collection on the default limit is
/// unaffected. The Cyrillic word is 23 characters but 46 UTF-8 bytes: the
/// limit is bytes, not characters.
#[test]
fn max_token_bytes_is_per_collection() {
    let root = std::env::temp_dir().join("kb-mcp-stemming-limit");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("default")).unwrap();
    std::fs::create_dir_all(root.join("raised")).unwrap();
    std::fs::create_dir_all(root.join("ru-raised")).unwrap();
    let long_token = "z".repeat(45);
    let cyrillic_token = "высококвалифицированный";
    assert!(
        cyrillic_token.len() > 40,
        "the fixture word must exceed the default 40 bytes"
    );
    std::fs::write(
        root.join("default/long.md"),
        format!("# Long\n\n{long_token} stays here.\n"),
    )
    .unwrap();
    std::fs::write(
        root.join("raised/long.md"),
        format!("# Long\n\n{long_token} stays here.\n"),
    )
    .unwrap();
    std::fs::write(
        root.join("default/cyrillic.md"),
        format!("# Cyrillic\n\n{cyrillic_token} stays here.\n"),
    )
    .unwrap();
    std::fs::write(
        root.join("ru-raised/cyrillic.md"),
        format!("# Cyrillic\n\n{cyrillic_token} stays here.\n"),
    )
    .unwrap();

    let config = Config::from_ron(
        r#"(
            collections: [
                (name: "default", path: "default", description: "Default limit"),
                (name: "raised", path: "raised", description: "Raised limit", max_token_bytes: 80),
                (
                    name: "ru-raised",
                    path: "ru-raised",
                    description: "Raised Russian limit",
                    language: "russian",
                    max_token_bytes: 80,
                ),
            ],
        )"#,
    )
    .unwrap();
    let resolved = config.resolve(&root).unwrap();
    let index = Index::build(&resolved.collections);
    let engine = SearchEngine::build(&index.documents, &resolved.collections).unwrap();

    let paths = result_paths(&index, &engine, &long_token, None);
    assert_eq!(paths, ["long.md"], "only the raised limit indexes it");

    let paths = result_paths(&index, &engine, &long_token, Some("default"));
    assert!(paths.is_empty(), "the default collection still drops it");
    let paths = result_paths(&index, &engine, &long_token, Some("raised"));
    assert_eq!(paths, ["long.md"], "the raised collection finds it");

    // The Russian word in an English collection on the default limit drops
    // the 46-byte token; the Russian collection with the raised limit finds it.
    let paths = result_paths(&index, &engine, cyrillic_token, Some("default"));
    assert!(
        paths.is_empty(),
        "the default limit counts UTF-8 bytes, not characters"
    );
    let paths = result_paths(&index, &engine, cyrillic_token, Some("ru-raised"));
    assert_eq!(paths, ["cyrillic.md"], "the raised Russian limit finds it");

    std::fs::remove_dir_all(&root).ok();
}

/// One form per language: the page's form and the query's form are different
/// strings, and each collection's own stemmer has to conflate them. The pairs
/// are the actual outputs of tantivy's `frostem` algorithms, not guesses.
#[test]
fn every_language_finds_another_form_of_its_word() {
    let cases: &[(Language, &str, &str)] = &[
        (Language::Arabic, "كتاب", "كتابا"),
        (Language::Danish, "huse", "hus"),
        (Language::Dutch, "huizen", "huis"),
        (Language::English, "backups", "backup"),
        (Language::Finnish, "taloissa", "talo"),
        (Language::French, "maisons", "maison"),
        (Language::German, "häuser", "haus"),
        (Language::Greek, "σπίτια", "σπίτι"),
        (Language::Hungarian, "házak", "ház"),
        (Language::Italian, "case", "casa"),
        (Language::Norwegian, "husene", "hus"),
        (Language::Portuguese, "casas", "casa"),
        (Language::Romanian, "case", "casa"),
        (Language::Russian, "копии", "копия"),
        (Language::Spanish, "casas", "casa"),
        (Language::Swedish, "husen", "hus"),
        // SimpleTokenizer does not treat the Tamil virama as a word
        // character, so `வீடுகள்` loses its final mark; `வீடுகளா` does not.
        (Language::Tamil, "வீடுகளா", "வீடு"),
        (Language::Turkish, "evler", "ev"),
    ];
    assert_eq!(cases.len(), Language::ALL.len());

    for (language, page_form, query_form) in cases {
        assert_ne!(page_form, query_form, "the pair must test stemming");
        let name = language.as_str();
        let root = std::env::temp_dir().join(format!("kb-mcp-stemming-language-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("word.md"),
            format!("# {name}\n\nThe page says {page_form}.\n"),
        )
        .unwrap();
        let config = Config::from_ron(&format!(
            r#"(collections: [(name: "{name}", path: ".", description: "{name}", language: "{}")])"#,
            language.as_str()
        ))
        .unwrap();
        let resolved = config.resolve(&root).unwrap();
        let index = Index::build(&resolved.collections);
        let engine = SearchEngine::build(&index.documents, &resolved.collections).unwrap();

        let paths = result_paths(&index, &engine, query_form, Some(name));
        assert_eq!(
            paths,
            ["word.md"],
            "{query_form} finds a page with {page_form} in {name}"
        );

        std::fs::remove_dir_all(&root).ok();
    }
}

/// `language` applies to the whole collection: a mixed-language page is
/// stemmed once, in its collection's language, so a Russian page's English
/// word is an exact lowercased term, not English-stemmed.
#[test]
fn mixed_language_file_uses_its_collections_language() {
    let (root, index, collections) = language_fixture("mixed");
    let engine = SearchEngine::build(&index.documents, &collections).unwrap();

    // Russian stemming reaches the Russian word in the mixed page.
    let paths = result_paths(&index, &engine, "копия", Some("ru"));
    assert_eq!(paths, ["kopii.md"], "копия finds the mixed page's копии");

    // The English word survives the Russian analyzer as an exact token.
    let paths = result_paths(&index, &engine, "backups", Some("ru"));
    assert_eq!(
        paths,
        ["kopii.md"],
        "backups finds the Russian page exactly"
    );
    let paths = result_paths(&index, &engine, "Backups", Some("ru"));
    assert_eq!(paths, ["kopii.md"], "LowerCaser applies to foreign words");

    // But English stemming does not: the Russian page is not in English fields.
    let paths = result_paths(&index, &engine, "backup", Some("ru"));
    assert!(
        paths.is_empty(),
        "the Russian collection does not apply an English stemmer to its English words"
    );

    // The English collection beside it still stems as before.
    let paths = result_paths(&index, &engine, "backup", Some("en"));
    assert_eq!(paths, ["backups.md"], "the English collection stems backup");

    // Unfiltered, each language's fields match its own page: only the English
    // one stems `backup`, while both have the literal `backups`.
    let paths = result_paths(&index, &engine, "backup", None);
    assert_eq!(paths, ["backups.md"], "backup without a collection filter");
    let mut paths = result_paths(&index, &engine, "backups", None);
    paths.sort_unstable();
    assert_eq!(
        paths,
        ["backups.md", "kopii.md"],
        "backups without a collection filter"
    );

    std::fs::remove_dir_all(&root).ok();
}

/// `title:`, `description:`, `tags:` and `body:` reach a non-default
/// collection's fields, not just the default key's un-suffixed fields.
#[test]
fn explicit_field_aliases_reach_non_default_language_fields() {
    let root = std::env::temp_dir().join("kb-mcp-stemming-aliases");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("kopii.md"),
        "---\ndescription: \"описание резервных копий\"\ntags: [specialtag]\n---\n# Резервные копии\n\nВ статье говорится о копии данных.\n",
    )
    .unwrap();

    let config = Config::from_ron(
        r#"(collections: [(name: "ru", path: ".", description: "Russian", language: "russian")])"#,
    )
    .unwrap();
    let resolved = config.resolve(&root).unwrap();
    let index = Index::build(&resolved.collections);
    let engine = SearchEngine::build(&index.documents, &resolved.collections).unwrap();

    for query in ["title:копия", "body:копия", "description:копия"] {
        let paths = result_paths(&index, &engine, query, Some("ru"));
        assert_eq!(paths, ["kopii.md"], "{query} reaches the Russian field");
    }
    let paths = result_paths(&index, &engine, "tags:specialtag", Some("ru"));
    assert_eq!(paths, ["kopii.md"], "tags reaches the Russian field");
    let paths = result_paths(&index, &engine, "title:\"Резервные копии\"", Some("ru"));
    assert_eq!(paths, ["kopii.md"], "a phrase reaches the Russian field");

    std::fs::remove_dir_all(&root).ok();
}

/// Without a collection filter, an explicit field name expands across every
/// selected collection's matching field, as the unfielded search does.
#[test]
fn explicit_field_aliases_search_every_selected_language() {
    let (root, index, collections) = language_fixture("field-aliases");
    let engine = SearchEngine::build(&index.documents, &collections).unwrap();

    let paths = result_paths(&index, &engine, "title:backup", None);
    assert_eq!(
        paths,
        ["backups.md"],
        "title:backup finds only the English-stemmed title"
    );
    let mut paths = result_paths(&index, &engine, "body:backups", None);
    paths.sort_unstable();
    assert_eq!(
        paths,
        ["backups.md", "kopii.md"],
        "body:backups reaches both languages"
    );
    let paths = result_paths(&index, &engine, "title:копия", None);
    assert_eq!(paths, ["kopii.md"], "title:копия reaches the Russian field");

    // The collection filter narrows the alias to that collection's fields.
    let paths = result_paths(&index, &engine, "title:backup", Some("ru"));
    assert!(paths.is_empty(), "the Russian title has no backup stem");
    let paths = result_paths(&index, &engine, "title:backup", Some("en"));
    assert_eq!(paths, ["backups.md"], "the English title stems backup");
    let paths = result_paths(&index, &engine, "body:backup", Some("ru"));
    assert!(paths.is_empty(), "the Russian body does not stem backup");

    std::fs::remove_dir_all(&root).ok();
}

/// The frontmatter fields use the same aliases as the body and title.
#[test]
fn explicit_field_aliases_reach_frontmatter_fields() {
    let root = std::env::temp_dir().join("kb-mcp-stemming-frontmatter");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("described.md"),
        "---\ndescription: \"Explains specialdesc\"\ntags: [specialtag]\n---\n# Described\n\nBody text.\n",
    )
    .unwrap();

    let config =
        Config::from_ron(r#"(collections: [(name: "en", path: ".", description: "English")])"#)
            .unwrap();
    let resolved = config.resolve(&root).unwrap();
    let index = Index::build(&resolved.collections);
    let engine = SearchEngine::build(&index.documents, &resolved.collections).unwrap();

    for query in ["description:specialdesc", "tags:specialtag"] {
        let paths = result_paths(&index, &engine, query, Some("en"));
        assert_eq!(
            paths,
            ["described.md"],
            "{query} finds the frontmatter field"
        );
    }

    std::fs::remove_dir_all(&root).ok();
}
