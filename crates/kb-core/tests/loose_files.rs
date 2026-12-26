//! Regression tests for loose root-level files (e.g. `languages/rust.md`).
//!
//! Documents sitting directly at a collection root used to get an empty
//! section, which made them invisible to `list_sections`, absent from the
//! digest's sections/topics, and unselectable by any search scope — even
//! though they were indexed and retrievable by exact path. They now carry
//! the `ROOT_SECTION` sentinel so every section-shaped view includes them.

#![expect(
    clippy::unwrap_used,
    reason = "a test: a failed setup step should fail it"
)]

use std::path::PathBuf;

use kb_core::config::{ResolvedCollection, SectionDef};
use kb_core::index::Index;
use kb_core::search::{DEFAULT_MAX_TOKEN_BYTES, Language};
use kb_core::types::ROOT_SECTION;

/// Build a fixture vault with one subdirectory section (`golang/`) and one
/// loose file (`rust.md`) at the collection root.
fn fixture_collection(test_name: &str) -> (PathBuf, ResolvedCollection) {
    let root = std::env::temp_dir().join(format!("kb-mcp-loose-files-{test_name}"));
    let _ = std::fs::remove_dir_all(&root);
    let languages = root.join("languages");
    std::fs::create_dir_all(languages.join("golang")).unwrap();

    std::fs::write(
        languages.join("golang/web-frameworks.md"),
        "# Go Web Frameworks\n\nGin and Echo are common Go web frameworks.\n",
    )
    .unwrap();
    std::fs::write(
        languages.join("rust.md"),
        "# Rust Best Practices\n\nOwnership and the borrow checker prevent data races.\n",
    )
    .unwrap();

    let collection = ResolvedCollection {
        name: "languages".to_string(),
        path: languages,
        description: "Language docs".to_string(),
        writable: false,
        sections: vec![SectionDef {
            prefix: "golang".to_string(),
            description: "Go docs".to_string(),
        }],
        exclude: kb_core::config::Exclude::default(),
        language: Language::English,
        max_token_bytes: DEFAULT_MAX_TOKEN_BYTES,
    };

    (root, collection)
}

#[test]
fn loose_root_file_gets_root_section() {
    let (root, collection) = fixture_collection("section");
    let index = Index::build(&[collection]);

    let rust = index.find_by_path("rust.md").expect("rust.md indexed");
    assert_eq!(rust.section, ROOT_SECTION);

    let go = index
        .find_by_path("golang/web-frameworks.md")
        .expect("golang doc indexed");
    assert_eq!(go.section, "golang");

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn loose_root_file_appears_in_section_listing() {
    let (root, collection) = fixture_collection("listing");
    let index = Index::build(&[collection]);

    let root_section = index
        .sections
        .iter()
        .find(|s| s.name == ROOT_SECTION && s.collection == "languages")
        .expect("root section listed");
    assert_eq!(root_section.doc_count, 1);

    // Every document is accounted for by some section.
    let counted: usize = index.sections.iter().map(|s| s.doc_count).sum();
    assert_eq!(counted, index.documents.len());

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn loose_root_file_appears_in_digest() {
    let (root, collection) = fixture_collection("digest");
    let index = Index::build(&[collection]);

    let digest = kb_core::format::format_digest(&index.documents, &index.sections, None);
    assert!(
        digest.contains(ROOT_SECTION),
        "digest lists the root section: {digest}"
    );
    assert!(
        digest.contains("Rust Best Practices"),
        "digest surfaces the loose doc's topic: {digest}"
    );

    std::fs::remove_dir_all(&root).ok();
}

mod search {
    use kb_core::search::SearchEngine;
    use kb_core::types::ROOT_SECTION;

    use super::fixture_collection;

    #[test]
    fn loose_root_file_is_searchable_and_scopable() {
        let (root, collection) = fixture_collection("search");
        let index = kb_core::index::Index::build(std::slice::from_ref(&collection));
        let engine = SearchEngine::build(&index.documents, std::slice::from_ref(&collection))
            .expect("index builds");

        // Unscoped search finds the loose doc.
        let results = engine.search(&index.documents, "ownership borrow checker", None, None, 10);
        assert!(
            results
                .iter()
                .any(|r| index.documents[r.doc_index].path == "rust.md"),
            "unscoped search finds rust.md"
        );

        // The root section is a selectable scope.
        let results = engine.search(
            &index.documents,
            "ownership borrow checker",
            None,
            Some(ROOT_SECTION),
            10,
        );
        assert!(
            results
                .iter()
                .any(|r| index.documents[r.doc_index].path == "rust.md"),
            "scope \"{ROOT_SECTION}\" selects rust.md"
        );

        // A subdirectory scope still excludes it.
        let results = engine.search(
            &index.documents,
            "ownership borrow checker",
            None,
            Some("golang"),
            10,
        );
        assert!(
            results
                .iter()
                .all(|r| index.documents[r.doc_index].path != "rust.md"),
            "scope \"golang\" excludes rust.md"
        );

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_rebuild_forgets_the_old_text_of_an_edited_file() {
        let (root, collection) = fixture_collection("rebuild");
        let rust = root.join("languages").join("rust.md");
        std::fs::write(&rust, "# Rust\n\nThe version says oldtoken.\n").unwrap();
        let index = kb_core::index::Index::build(std::slice::from_ref(&collection));
        let engine = SearchEngine::build(&index.documents, std::slice::from_ref(&collection))
            .expect("index builds");
        assert_eq!(
            engine
                .search(&index.documents, "oldtoken", None, None, 10)
                .len(),
            1
        );

        std::fs::write(&rust, "# Rust\n\nThe version says newtoken.\n").unwrap();
        let index = kb_core::index::Index::build(std::slice::from_ref(&collection));
        engine
            .rebuild(&index.documents, std::slice::from_ref(&collection))
            .expect("index rebuilds");
        assert!(
            engine
                .search(&index.documents, "oldtoken", None, None, 10)
                .is_empty()
        );
        assert_eq!(
            engine
                .search(&index.documents, "newtoken", None, None, 10)
                .len(),
            1
        );

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_word_deep_in_a_long_document_is_found() {
        let (root, collection) = fixture_collection("depth");
        let filler =
            "river stone lamp orchard ladder window copper meadow harbor lantern ".repeat(400);
        std::fs::write(
            root.join("languages").join("long.md"),
            format!("# Long\n\n{filler}\n\nThe marker deepmarker sits here.\n\n{filler}\n"),
        )
        .unwrap();
        let index = kb_core::index::Index::build(std::slice::from_ref(&collection));
        let engine = SearchEngine::build(&index.documents, std::slice::from_ref(&collection))
            .expect("index builds");

        let results = engine.search(&index.documents, "deepmarker", None, None, 10);
        assert_eq!(results.len(), 1, "a word 28 KB into a page is searchable");
        assert!(
            results[0].excerpt.contains("deepmarker"),
            "{}",
            results[0].excerpt
        );

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn frontmatter_description_and_tags_are_searchable() {
        let (root, collection) = fixture_collection("frontmatter");
        std::fs::write(
            root.join("languages").join("described.md"),
            "---\ndescription: \"Explains the quellmoot procedure\"\ntags: [tagzzz]\n---\n# Described\n\nBody text about rivers.\n",
        )
        .unwrap();
        let index = kb_core::index::Index::build(std::slice::from_ref(&collection));
        let engine = SearchEngine::build(&index.documents, std::slice::from_ref(&collection))
            .expect("index builds");

        for query in ["quellmoot", "tagzzz"] {
            let results = engine.search(&index.documents, query, None, None, 10);
            assert_eq!(results.len(), 1, "{query} finds the page");
            assert_eq!(index.documents[results[0].doc_index].path, "described.md");
            // The excerpt falls back to the body's first paragraph.
            assert!(
                results[0].excerpt.contains("rivers"),
                "{}",
                results[0].excerpt
            );
        }

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_page_matching_some_words_is_found_and_more_words_rank_higher() {
        let (root, collection) = fixture_collection("any-word");
        let dir = root.join("languages");
        std::fs::write(
            dir.join("falcon.md"),
            "# Falcons\n\nThe falcon flies fast over the valley.\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("valley.md"),
            "# Valleys\n\nA valley between hills.\n",
        )
        .unwrap();
        let index = kb_core::index::Index::build(std::slice::from_ref(&collection));
        let engine = SearchEngine::build(&index.documents, std::slice::from_ref(&collection))
            .expect("index builds");
        let paths = |query: &str| -> Vec<String> {
            engine
                .search(&index.documents, query, None, None, 10)
                .iter()
                .map(|r| index.documents[r.doc_index].path.clone())
                .collect()
        };

        assert_eq!(paths("falcon nosuchword"), ["falcon.md"]);
        assert_eq!(
            paths("how do falcons fly").first().map(String::as_str),
            Some("falcon.md")
        );
        assert_eq!(paths("falcon valley"), ["falcon.md", "valley.md"]);
        assert_eq!(paths("+falcon valley"), ["falcon.md"], "+ requires a word");

        std::fs::remove_dir_all(&root).ok();
    }
}
