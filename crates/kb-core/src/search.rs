//! Full-text search: a BM25 index over every collection, held in memory.
//!
//! The index is built from the parsed documents with tantivy and rebuilt
//! whenever they change. Markdown collections are small enough that a rebuild
//! is quick, so there is no index on disk to keep in step with the files, and
//! a changed or removed document can never be found by its old text.

use std::sync::{PoisonError, RwLock, RwLockReadGuard};
use std::time::SystemTime;

use anyhow::{Context, Result};
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{
    Field, IndexRecordOption, STORED, STRING, Schema, TextFieldIndexing, TextOptions, Value,
};
use tantivy::snippet::SnippetGenerator;
use tantivy::{Index, IndexReader, IndexWriter, ReloadPolicy, TantivyDocument, doc};

use crate::types::Document;

/// The writer's memory budget: tantivy's minimum for one thread, which is
/// plenty for a markdown collection.
const WRITER_MEMORY_BYTES: usize = 15_000_000;

/// Longest excerpt, in characters, taken around the best match in a body.
const EXCERPT_CHARS: usize = 300;

/// How much a match counts in each field against one in the body: a page's
/// title, description and tags say what it is about in a few words.
const TITLE_BOOST: f32 = 2.0;
const DESCRIPTION_BOOST: f32 = 1.5;
const TAGS_BOOST: f32 = 1.5;

pub struct SearchResult {
    pub doc_index: usize,
    pub score: f64,
    pub excerpt: String,
}

/// The search index, swapped whole on rebuild so a search always sees one
/// consistent build.
pub struct SearchEngine {
    built: RwLock<Built>,
}

struct Built {
    index: Index,
    reader: IndexReader,
    fields: Fields,
    /// When this build started; a collection changed after it is stale.
    at: SystemTime,
}

#[derive(Clone, Copy)]
struct Fields {
    collection: Field,
    path: Field,
    title: Field,
    description: Field,
    tags: Field,
    body: Field,
}

impl SearchEngine {
    /// Index `documents`.
    ///
    /// # Errors
    ///
    /// tantivy cannot create the index or add a document to it.
    pub fn build(documents: &[Document]) -> Result<Self> {
        Ok(Self {
            built: RwLock::new(Built::new(documents)?),
        })
    }

    /// Replace the index with one built from `documents`.
    ///
    /// # Errors
    ///
    /// The new index cannot be built; the old one is kept.
    pub fn rebuild(&self, documents: &[Document]) -> Result<()> {
        let built = Built::new(documents)?;
        *self.built.write().unwrap_or_else(PoisonError::into_inner) = built;
        Ok(())
    }

    /// When the current index started to be built.
    pub fn built_at(&self) -> SystemTime {
        self.read().at
    }

    fn read(&self) -> RwLockReadGuard<'_, Built> {
        self.built.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Search for `query_str`, best first, at most `max_results` documents.
    ///
    /// `documents` must be the list the index was built from, or a later
    /// rebuild of it: hits are matched to it by collection and path, and a hit
    /// with no match is dropped.
    pub fn search(
        &self,
        documents: &[Document],
        query_str: &str,
        collection: Option<&str>,
        scope: Option<&str>,
        max_results: usize,
    ) -> Vec<SearchResult> {
        if query_str.trim().is_empty() || max_results == 0 {
            return vec![];
        }
        let found = self
            .read()
            .search(documents, query_str, collection, scope, max_results);
        found.unwrap_or_else(|e| {
            tracing::warn!("search for {query_str:?} failed: {e:#}");
            vec![]
        })
    }
}

impl Built {
    fn new(documents: &[Document]) -> Result<Self> {
        let at = SystemTime::now();
        let mut schema = Schema::builder();
        // Stemmed, with positions for phrase queries.
        let text = TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer("en_stem")
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        );
        let fields = Fields {
            collection: schema.add_text_field("collection", STRING | STORED),
            path: schema.add_text_field("path", STRING | STORED),
            title: schema.add_text_field("title", text.clone()),
            description: schema.add_text_field("description", text.clone()),
            tags: schema.add_text_field("tags", text.clone()),
            body: schema.add_text_field("body", text | STORED),
        };
        let index = Index::create_in_ram(schema.build());

        let mut writer: IndexWriter = index
            .writer_with_num_threads(1, WRITER_MEMORY_BYTES)
            .context("failed to create the index writer")?;
        for d in documents {
            let description = d
                .frontmatter
                .get("description")
                .and_then(serde_yaml::Value::as_str)
                .unwrap_or_default();
            writer
                .add_document(doc!(
                    fields.collection => d.collection.as_str(),
                    fields.path => d.path.as_str(),
                    fields.title => d.title.as_str(),
                    fields.description => description,
                    fields.tags => d.tags.join(" "),
                    fields.body => d.body.as_str(),
                ))
                .with_context(|| format!("failed to index {}/{}", d.collection, d.path))?;
        }
        writer.commit().context("failed to commit the index")?;

        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()
            .context("failed to open the index")?;
        Ok(Self {
            index,
            reader,
            fields,
            at,
        })
    }

    fn search(
        &self,
        documents: &[Document],
        query_str: &str,
        collection: Option<&str>,
        scope: Option<&str>,
        max_results: usize,
    ) -> Result<Vec<SearchResult>> {
        let f = self.fields;
        let mut parser =
            QueryParser::for_index(&self.index, vec![f.title, f.description, f.tags, f.body]);
        parser.set_field_boost(f.title, TITLE_BOOST);
        parser.set_field_boost(f.description, DESCRIPTION_BOOST);
        parser.set_field_boost(f.tags, TAGS_BOOST);
        // Words are ORed: a page matching more of them ranks higher, and one
        // missing word no longer empties the results. `+word` requires one.
        // A stray operator or quote is read as text rather than failing the search.
        let (query, _) = parser.parse_query_lenient(query_str);

        let searcher = self.reader.searcher();
        // Filters apply after ranking, so rank every document; collections are small.
        let limit = usize::try_from(searcher.num_docs()).unwrap_or(usize::MAX);
        if limit == 0 {
            return Ok(vec![]);
        }
        let hits = searcher.search(&query, &TopDocs::with_limit(limit).order_by_score())?;
        let mut snippets = SnippetGenerator::create(&searcher, &*query, f.body)?;
        snippets.set_max_num_chars(EXCERPT_CHARS);

        let mut results = Vec::new();
        for (score, address) in hits {
            let stored: TantivyDocument = searcher.doc(address)?;
            let text = |field| stored.get_first(field).and_then(|v| v.as_str());
            let (Some(coll), Some(path)) = (text(f.collection), text(f.path)) else {
                continue;
            };
            if collection.is_some_and(|c| c != coll) {
                continue;
            }
            let Some((doc_index, doc)) = documents
                .iter()
                .enumerate()
                .find(|(_, d)| d.collection == coll && d.path == path)
            else {
                continue;
            };
            if scope.is_some_and(|s| !doc.section.starts_with(s)) {
                continue;
            }

            let fragment = snippets
                .snippet_from_doc(&stored)
                .fragment()
                .trim()
                .to_string();
            // A match outside the body (title, description, tags) has no fragment of it.
            let excerpt = if fragment.is_empty() {
                crate::format::extract_summary(&doc.body)
            } else {
                fragment
            };
            results.push(SearchResult {
                doc_index,
                score: f64::from(score),
                excerpt,
            });
            if results.len() >= max_results {
                break;
            }
        }
        Ok(results)
    }
}
