//! Full-text search: a BM25 index over every collection, held in memory.
//!
//! The index is built from the parsed documents with tantivy and rebuilt
//! whenever they change. Markdown collections are small enough that a rebuild
//! is quick, so there is no index on disk to keep in step with the files, and
//! a changed or removed document can never be found by its old text.
//!
//! Tantivy fixes a tokenizer on the schema field, not on the document, so each
//! collection's language and token limit gets its own set of text fields: that
//! is what lets one document be stemmed in Russian while another is stemmed in
//! English beside it.

use std::collections::{HashMap, HashSet};
use std::sync::{PoisonError, RwLock, RwLockReadGuard};
use std::time::SystemTime;

use anyhow::{Context, Result};
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::query_grammar::{Occur, UserInputAst, UserInputLeaf};
use tantivy::schema::{
    Field, IndexRecordOption, STORED, STRING, Schema, TextFieldIndexing, TextOptions, Value,
};
use tantivy::snippet::SnippetGenerator;
use tantivy::tokenizer::{
    Language as TantivyLanguage, LowerCaser, RemoveLongFilter, SimpleTokenizer, Stemmer,
    TextAnalyzer,
};
use tantivy::{Index, IndexReader, IndexWriter, ReloadPolicy, TantivyDocument, doc};

use crate::config::ResolvedCollection;
use crate::types::Document;

/// The writer's memory budget: tantivy's minimum for one thread, which is
/// plenty for a markdown collection.
const WRITER_MEMORY_BYTES: usize = 15_000_000;

/// Longest excerpt, in characters, taken around the best match in a body.
const EXCERPT_CHARS: usize = 300;

/// The long-token cutoff a collection gets when it does not name one, taken
/// from tantivy's built-in `en_stem` tokenizer so existing collections are
/// indexed exactly as before.
pub const DEFAULT_MAX_TOKEN_BYTES: usize = 40;

/// How much a match counts in each field against one in the body: a page's
/// title, description and tags say what it is about in a few words.
const TITLE_BOOST: f32 = 2.0;
const DESCRIPTION_BOOST: f32 = 1.5;
const TAGS_BOOST: f32 = 1.5;

/// The languages tantivy's `stemmer` feature ships a stemmer for, named as
/// they are accepted in `collections.ron`.
///
/// English is the default because every collection indexed before
/// collections had a language used tantivy's `en_stem`; the other names follow
/// tantivy's `Language` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Language {
    Arabic,
    Danish,
    Dutch,
    #[default]
    English,
    Finnish,
    French,
    German,
    Greek,
    Hungarian,
    Italian,
    Norwegian,
    Portuguese,
    Romanian,
    Russian,
    Spanish,
    Swedish,
    Tamil,
    Turkish,
}

impl Language {
    /// Every language a collection's `language` may name, in enum order.
    pub const ALL: &'static [Self] = &[
        Self::Arabic,
        Self::Danish,
        Self::Dutch,
        Self::English,
        Self::Finnish,
        Self::French,
        Self::German,
        Self::Greek,
        Self::Hungarian,
        Self::Italian,
        Self::Norwegian,
        Self::Portuguese,
        Self::Romanian,
        Self::Russian,
        Self::Spanish,
        Self::Swedish,
        Self::Tamil,
        Self::Turkish,
    ];

    /// Every accepted value, as one string an unknown-language error can quote.
    pub const ALLOWED: &'static str = "arabic, danish, dutch, english, finnish, french, german, greek, hungarian, \
         italian, norwegian, portuguese, romanian, russian, spanish, swedish, tamil, turkish";

    /// The exact `collections.ron` spelling of this language.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Arabic => "arabic",
            Self::Danish => "danish",
            Self::Dutch => "dutch",
            Self::English => "english",
            Self::Finnish => "finnish",
            Self::French => "french",
            Self::German => "german",
            Self::Greek => "greek",
            Self::Hungarian => "hungarian",
            Self::Italian => "italian",
            Self::Norwegian => "norwegian",
            Self::Portuguese => "portuguese",
            Self::Romanian => "romanian",
            Self::Russian => "russian",
            Self::Spanish => "spanish",
            Self::Swedish => "swedish",
            Self::Tamil => "tamil",
            Self::Turkish => "turkish",
        }
    }

    /// The language named by an exact `collections.ron` spelling.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.iter().find(|l| l.as_str() == value).copied()
    }

    const fn tantivy(self) -> TantivyLanguage {
        match self {
            Self::Arabic => TantivyLanguage::Arabic,
            Self::Danish => TantivyLanguage::Danish,
            Self::Dutch => TantivyLanguage::Dutch,
            Self::English => TantivyLanguage::English,
            Self::Finnish => TantivyLanguage::Finnish,
            Self::French => TantivyLanguage::French,
            Self::German => TantivyLanguage::German,
            Self::Greek => TantivyLanguage::Greek,
            Self::Hungarian => TantivyLanguage::Hungarian,
            Self::Italian => TantivyLanguage::Italian,
            Self::Norwegian => TantivyLanguage::Norwegian,
            Self::Portuguese => TantivyLanguage::Portuguese,
            Self::Romanian => TantivyLanguage::Romanian,
            Self::Russian => TantivyLanguage::Russian,
            Self::Spanish => TantivyLanguage::Spanish,
            Self::Swedish => TantivyLanguage::Swedish,
            Self::Tamil => TantivyLanguage::Tamil,
            Self::Turkish => TantivyLanguage::Turkish,
        }
    }
}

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
    fields: IdentityFields,
    /// One set of text fields per distinct `(language, token limit)`, because
    /// tantivy fixes a field's tokenizer in its schema: a document can only be
    /// analyzed in its collection's language by being indexed into fields
    /// configured for that language.
    text_by_key: HashMap<AnalyzerKey, TextFields>,
    /// Each collection's key, so a document is indexed in its own fields and a
    /// hit's excerpt is built from the body field it was indexed into.
    key_by_collection: HashMap<String, AnalyzerKey>,
    /// When this build started; a collection changed after it is stale.
    at: SystemTime,
}

/// The fields every language's documents share.
#[derive(Clone, Copy)]
struct IdentityFields {
    collection: Field,
    path: Field,
}

/// The stemmed fields, which differ only by the stemmer and token limit.
#[derive(Clone, Copy)]
struct TextFields {
    title: Field,
    description: Field,
    tags: Field,
    body: Field,
}

/// An analyzer key. Collections sharing a key share one analyzer and one set
/// of text fields; a different limit needs different fields because the
/// tokenizer decides which tokens are indexed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct AnalyzerKey {
    language: Language,
    max_token_bytes: usize,
}

impl AnalyzerKey {
    const fn new(collection: &ResolvedCollection) -> Self {
        Self {
            language: collection.language,
            max_token_bytes: collection.max_token_bytes,
        }
    }

    /// A tokenizer name unique to one `(language, limit)` pair.
    fn tokenizer_name(&self) -> String {
        format!(
            "kb_{}_{}_stem",
            self.language.as_str(),
            self.max_token_bytes
        )
    }

    /// Whether this is the key every collection had before they could name a
    /// language or limit; its fields keep the schema's old names.
    const fn is_default(&self) -> bool {
        matches!(self.language, Language::English)
            && self.max_token_bytes == DEFAULT_MAX_TOKEN_BYTES
    }

    fn analyzer(&self) -> TextAnalyzer {
        // The same stages as tantivy's built-in `default`/`en_stem` tokenizers:
        // stemmers expect lowercased tokens, and the long-token cutoff is
        // byte-based, so it stays configurable rather than hardcoding 40 for
        // scripts whose words are longer in UTF-8.
        TextAnalyzer::builder(SimpleTokenizer::default())
            .filter(RemoveLongFilter::limit(self.max_token_bytes))
            .filter(LowerCaser)
            .filter(Stemmer::new(self.language.tantivy()))
            .build()
    }
}

fn text_field_name(base: &str, key: &AnalyzerKey) -> String {
    if key.is_default() {
        base.to_string()
    } else {
        format!("{base}_{}_{}", key.language.as_str(), key.max_token_bytes)
    }
}

/// The user-facing text-field names, mapped to every selected key's physical
/// fields.
///
/// Tantivy fixes a field's tokenizer in the schema, so each key has its own
/// `title_russian_40`-style field. Queries still say `title:`; the parser
/// expands those aliases to the selected keys' physical fields.
#[derive(Debug, Clone)]
struct FieldAliases {
    title: Vec<String>,
    description: Vec<String>,
    tags: Vec<String>,
    body: Vec<String>,
}

impl FieldAliases {
    fn new(keys: &[AnalyzerKey]) -> Self {
        let names = |base: &str| {
            keys.iter()
                .map(|key| text_field_name(base, key))
                .collect::<Vec<_>>()
        };
        Self {
            title: names("title"),
            description: names("description"),
            tags: names("tags"),
            body: names("body"),
        }
    }

    fn get(&self, name: &str) -> Option<&[String]> {
        match name {
            "title" => Some(&self.title),
            "description" => Some(&self.description),
            "tags" => Some(&self.tags),
            "body" => Some(&self.body),
            _ => None,
        }
    }
}

/// Expand a user's `title:`-style field name into its physical fields.
///
/// One physical field is replaced in place; several become a should-clause so
/// an explicit field search reaches every selected language's field, as the
/// unfielded search already does. Occurs, boosts, phrases and boundaries are
/// left to the surrounding AST, so `-title:x` still excludes a hit in any of
/// them and `title:x^2` boosts the whole expansion.
fn expand_field_aliases(ast: UserInputAst, aliases: &FieldAliases) -> UserInputAst {
    match ast {
        UserInputAst::Clause(children) => UserInputAst::Clause(
            children
                .into_iter()
                .map(|(occur, child)| (occur, expand_field_aliases(child, aliases)))
                .collect(),
        ),
        UserInputAst::Boost(child, boost) => {
            UserInputAst::Boost(Box::new(expand_field_aliases(*child, aliases)), boost)
        }
        UserInputAst::Leaf(leaf) => expand_leaf(*leaf, aliases),
    }
}

fn expand_leaf(leaf: UserInputLeaf, aliases: &FieldAliases) -> UserInputAst {
    let field_name = match &leaf {
        UserInputLeaf::Literal(literal) => literal.field_name.as_deref(),
        UserInputLeaf::Range { field, .. }
        | UserInputLeaf::Set { field, .. }
        | UserInputLeaf::Regex { field, .. } => field.as_deref(),
        UserInputLeaf::Exists { field } => Some(field.as_str()),
        UserInputLeaf::All => None,
    };
    let Some(fields) = field_name.and_then(|name| aliases.get(name)).map(Vec::from) else {
        return UserInputAst::Leaf(Box::new(leaf));
    };
    let Some(field) = fields.first() else {
        return UserInputAst::Leaf(Box::new(leaf));
    };
    if fields.len() == 1 {
        return UserInputAst::Leaf(Box::new(with_field(leaf, field.clone())));
    }
    UserInputAst::Clause(
        fields
            .iter()
            .map(|field| {
                (
                    Some(Occur::Should),
                    UserInputAst::Leaf(Box::new(with_field(leaf.clone(), field.clone()))),
                )
            })
            .collect(),
    )
}

fn with_field(leaf: UserInputLeaf, field: String) -> UserInputLeaf {
    match leaf {
        UserInputLeaf::Literal(mut literal) => {
            literal.field_name = Some(field);
            UserInputLeaf::Literal(literal)
        }
        UserInputLeaf::Range {
            field: _,
            lower,
            upper,
        } => UserInputLeaf::Range {
            field: Some(field),
            lower,
            upper,
        },
        UserInputLeaf::Set { field: _, elements } => UserInputLeaf::Set {
            field: Some(field),
            elements,
        },
        UserInputLeaf::Exists { field: _ } => UserInputLeaf::Exists { field },
        UserInputLeaf::Regex { field: _, pattern } => UserInputLeaf::Regex {
            field: Some(field),
            pattern,
        },
        UserInputLeaf::All => UserInputLeaf::All,
    }
}

impl SearchEngine {
    /// Index `documents`, in the language and token limit each `collections`
    /// entry configures.
    ///
    /// # Errors
    ///
    /// tantivy cannot create the index or add a document to it, or a document
    /// belongs to no collection in `collections`.
    pub fn build(documents: &[Document], collections: &[ResolvedCollection]) -> Result<Self> {
        Ok(Self {
            built: RwLock::new(Built::new(documents, collections)?),
        })
    }

    /// Replace the index with one built from `documents`, with the same
    /// `collections` the current index was built with.
    ///
    /// # Errors
    ///
    /// The new index cannot be built; the old one is kept.
    pub fn rebuild(
        &self,
        documents: &[Document],
        collections: &[ResolvedCollection],
    ) -> Result<()> {
        let built = Built::new(documents, collections)?;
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
    fn new(documents: &[Document], collections: &[ResolvedCollection]) -> Result<Self> {
        let at = SystemTime::now();
        let mut key_by_collection = HashMap::new();
        let mut unique_keys = HashSet::new();
        for collection in collections {
            let key = AnalyzerKey::new(collection);
            key_by_collection.insert(collection.name.clone(), key);
            unique_keys.insert(key);
        }
        // HashMap iteration is unordered; sorting keeps the schema and the
        // query's default fields stable for identical configurations.
        let mut keys: Vec<_> = unique_keys.into_iter().collect();
        keys.sort_unstable();

        let mut schema = Schema::builder();
        let fields = IdentityFields {
            collection: schema.add_text_field("collection", STRING | STORED),
            path: schema.add_text_field("path", STRING | STORED),
        };
        let mut text_by_key = HashMap::new();
        for key in &keys {
            let tokenizer = key.tokenizer_name();
            // Stemmed, with positions for phrase queries.
            let text = TextOptions::default().set_indexing_options(
                TextFieldIndexing::default()
                    .set_tokenizer(&tokenizer)
                    .set_index_option(IndexRecordOption::WithFreqsAndPositions),
            );
            let body = text.clone() | STORED;
            let text_fields = TextFields {
                title: schema.add_text_field(&text_field_name("title", key), text.clone()),
                description: schema
                    .add_text_field(&text_field_name("description", key), text.clone()),
                tags: schema.add_text_field(&text_field_name("tags", key), text),
                body: schema.add_text_field(&text_field_name("body", key), body),
            };
            text_by_key.insert(*key, text_fields);
        }
        let index = Index::create_in_ram(schema.build());
        for key in &keys {
            index
                .tokenizers()
                .register(&key.tokenizer_name(), key.analyzer());
        }

        let mut writer: IndexWriter = index
            .writer_with_num_threads(1, WRITER_MEMORY_BYTES)
            .context("failed to create the index writer")?;
        for d in documents {
            let key = key_by_collection.get(&d.collection).with_context(|| {
                format!(
                    "document {}/{} is not in a configured collection",
                    d.collection, d.path
                )
            })?;
            let text = text_by_key
                .get(key)
                .with_context(|| format!("no fields for document {}/{}", d.collection, d.path))?;
            let description = d
                .frontmatter
                .get("description")
                .and_then(serde_yaml::Value::as_str)
                .unwrap_or_default();
            writer
                .add_document(doc!(
                    fields.collection => d.collection.as_str(),
                    fields.path => d.path.as_str(),
                    text.title => d.title.as_str(),
                    text.description => description,
                    text.tags => d.tags.join(" "),
                    text.body => d.body.as_str(),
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
            text_by_key,
            key_by_collection,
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
        // A collection's documents are only in its own fields, so a filtered
        // search does not need the other languages' analyzers at all.
        let mut keys: Vec<_> = collection
            .and_then(|name| self.key_by_collection.get(name).copied())
            .into_iter()
            .collect();
        if collection.is_none() {
            keys.extend(self.text_by_key.keys().copied());
            // HashMap iteration is unordered; sorting keeps the query's
            // default fields stable for identical configurations.
            keys.sort_unstable();
        }
        let default_fields = keys
            .iter()
            .filter_map(|key| self.text_by_key.get(key))
            .flat_map(|text| [text.title, text.description, text.tags, text.body])
            .collect::<Vec<_>>();
        if default_fields.is_empty() {
            return Ok(vec![]);
        }
        let mut parser = QueryParser::for_index(&self.index, default_fields);
        for key in &keys {
            let Some(text) = self.text_by_key.get(key) else {
                continue;
            };
            parser.set_field_boost(text.title, TITLE_BOOST);
            parser.set_field_boost(text.description, DESCRIPTION_BOOST);
            parser.set_field_boost(text.tags, TAGS_BOOST);
        }
        // Words are ORed: a page matching more of them ranks higher, and one
        // missing word no longer empties the results. `+word` requires one.
        // A stray operator or quote is read as text rather than failing the search.
        // Parsing first, then expanding aliases, lets `title:` reach this
        // search's language fields instead of only the default key's `title`.
        let aliases = FieldAliases::new(&keys);
        let (ast, _) = tantivy::query_grammar::parse_query_lenient(query_str);
        let ast = expand_field_aliases(ast, &aliases);
        let (query, _) = parser.build_query_from_user_input_ast_lenient(ast);

        let searcher = self.reader.searcher();
        // Filters apply after ranking, so rank every document; collections are small.
        let limit = usize::try_from(searcher.num_docs()).unwrap_or(usize::MAX);
        if limit == 0 {
            return Ok(vec![]);
        }
        let hits = searcher.search(&query, &TopDocs::with_limit(limit).order_by_score())?;
        let mut snippets = HashMap::new();
        for key in &keys {
            let Some(text) = self.text_by_key.get(key) else {
                continue;
            };
            let mut snippet = SnippetGenerator::create(&searcher, &*query, text.body)?;
            snippet.set_max_num_chars(EXCERPT_CHARS);
            snippets.insert(*key, snippet);
        }

        let mut results = Vec::new();
        for (score, address) in hits {
            let stored: TantivyDocument = searcher.doc(address)?;
            let stored_text = |field| stored.get_first(field).and_then(|v| v.as_str());
            let (Some(coll), Some(path)) = (
                stored_text(self.fields.collection),
                stored_text(self.fields.path),
            ) else {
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

            // A hit from these fields always has a generator for them.
            let Some(fragment) = self
                .key_by_collection
                .get(coll)
                .and_then(|key| snippets.get(key))
                .map(|snippets| {
                    snippets
                        .snippet_from_doc(&stored)
                        .fragment()
                        .trim()
                        .to_string()
                })
            else {
                continue;
            };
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

#[cfg(test)]
mod tests {
    use tantivy::tokenizer::TokenStream;

    use super::*;

    /// A set of fields is built for every language, not just the one the
    /// issue's example uses: tantivy's stemmers cover languages with very
    /// different UTF-8 encodings, and each mapping must exist. Actual word
    /// pairs are covered by the integration test.
    #[test]
    fn every_language_parses_round_trip_and_builds_an_analyzer() {
        let mut names = HashSet::new();
        for language in Language::ALL {
            assert_eq!(Language::parse(language.as_str()), Some(*language));
            assert!(names.insert(language.as_str()), "duplicated name");

            let key = AnalyzerKey {
                language: *language,
                max_token_bytes: 80,
            };
            let mut analyzer = key.analyzer();
            let mut token_count = 0;
            analyzer.token_stream("testword").process(&mut |_| {
                token_count += 1;
            });
            assert!(
                token_count > 0,
                "{} analyzer produced no tokens",
                language.as_str()
            );
        }
        assert_eq!(names.len(), Language::ALL.len());
    }

    #[test]
    fn only_the_default_key_keeps_the_untouched_field_names() {
        let default = AnalyzerKey {
            language: Language::English,
            max_token_bytes: DEFAULT_MAX_TOKEN_BYTES,
        };
        assert!(default.is_default());
        assert_eq!(text_field_name("body", &default), "body");

        let russian = AnalyzerKey {
            language: Language::Russian,
            max_token_bytes: DEFAULT_MAX_TOKEN_BYTES,
        };
        assert!(!russian.is_default());
        assert_eq!(text_field_name("body", &russian), "body_russian_40");

        let aliases = FieldAliases::new(&[default, russian]);
        for base in ["title", "description", "tags", "body"] {
            assert_eq!(
                aliases.get(base),
                Some([base.to_string(), format!("{base}_russian_40")].as_slice()),
                "{base} aliases both keys"
            );
        }
        assert_eq!(aliases.get("collection"), None);
        assert_eq!(aliases.get("title_russian_40"), None);
    }
}
