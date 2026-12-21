//! One loaded Bible edition: verse texts, chapter layout and a phrase index.
//!
//! Search runs in two layers (AGENTS.md §8): an explicit reference wins when
//! the input is one; otherwise the phrase index ranks verses and widens a
//! hit to neighbouring verses when a quotation runs across a boundary. Every
//! result is real text from this edition. Low scores abstain.

use std::collections::HashMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::assets::ContentAssets;
use super::catalog::{Catalog, EditionInfo, read_json};
use super::reference::{ParsedReference, parse_reference};
use crate::errors::{AppError, AppResult};
use crate::text::index::{
    MatchMethod, MatchQuality, PreparedQuery, Score, SearchOptions, TextIndex, highlight_ranges,
};

#[derive(Deserialize)]
struct BookFile {
    c: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VerseKey {
    book: u8,
    chapter: u16,
    verse: u16,
}

pub struct BibleEdition {
    pub info: EditionInfo,
    keys: Vec<VerseKey>,
    texts: Vec<String>,
    chapters: HashMap<(u8, u16), Range<u32>>,
    index: TextIndex,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceResult {
    pub book: String,
    pub book_name: String,
    pub chapter: u16,
    pub verse_start: Option<u16>,
    pub verse_end: Option<u16>,
    pub label: String,
    /// The passage text when verses were given (first verses only, capped).
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptureHit {
    pub book: String,
    pub book_name: String,
    pub chapter: u16,
    pub verse_start: u16,
    pub verse_end: u16,
    pub label: String,
    pub edition: String,
    pub text: String,
    /// UTF-16 ranges of `text` that match the query.
    pub highlights: Vec<[u32; 2]>,
    pub method: MatchMethod,
    pub quality: MatchQuality,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptureSearchResponse {
    pub edition: String,
    pub reference: Option<ReferenceResult>,
    pub results: Vec<ScriptureHit>,
    /// True when a text search ran and nothing was good enough to show.
    pub no_match: bool,
}

/// Longest passage a single reference or hit will carry.
pub const MAX_PASSAGE_VERSES: u16 = 40;

pub fn format_label(book_name: &str, chapter: u16, start: Option<u16>, end: Option<u16>) -> String {
    match (start, end) {
        (Some(s), Some(e)) if e > s => format!("{book_name} {chapter}:{s}–{e}"),
        (Some(s), _) => format!("{book_name} {chapter}:{s}"),
        _ => format!("{book_name} {chapter}"),
    }
}

impl BibleEdition {
    pub fn load(
        assets: &dyn ContentAssets,
        catalog: &Catalog,
        edition_id: &str,
    ) -> AppResult<Self> {
        let info = catalog
            .edition(edition_id)
            .cloned()
            .ok_or(AppError::NotFound("Bible edition"))?;
        let mut keys = Vec::with_capacity(31_200);
        let mut texts = Vec::with_capacity(31_200);
        let mut chapters = HashMap::new();
        for (b, book) in catalog.books.iter().enumerate() {
            let file: BookFile = read_json(
                assets,
                &format!("data/bibles/{}/{}.json", info.id, book.code),
            )?;
            for (c, verses) in file.c.into_iter().enumerate() {
                let start = keys.len() as u32;
                for (v, text) in verses.into_iter().enumerate() {
                    if text.is_empty() {
                        continue;
                    }
                    keys.push(VerseKey {
                        book: b as u8,
                        chapter: c as u16 + 1,
                        verse: v as u16 + 1,
                    });
                    texts.push(text);
                }
                chapters.insert((b as u8, c as u16 + 1), start..keys.len() as u32);
            }
        }
        let index = TextIndex::build(texts.iter());
        Ok(Self {
            info,
            keys,
            texts,
            chapters,
            index,
        })
    }

    /// Verse numbers and texts in `start..=end` of one chapter.
    pub fn verses(&self, book: usize, chapter: u16, start: u16, end: u16) -> Vec<(u16, &str)> {
        let Some(range) = self.chapters.get(&(book as u8, chapter)) else {
            return Vec::new();
        };
        range
            .clone()
            .filter_map(|i| {
                let key = self.keys[i as usize];
                (key.verse >= start && key.verse <= end)
                    .then(|| (key.verse, self.texts[i as usize].as_str()))
            })
            .collect()
    }

    pub fn last_verse(&self, book: usize, chapter: u16) -> Option<u16> {
        let range = self.chapters.get(&(book as u8, chapter))?;
        range.clone().last().map(|i| self.keys[i as usize].verse)
    }

    pub fn search(&self, catalog: &Catalog, query: &str, limit: usize) -> ScriptureSearchResponse {
        let mut response = ScriptureSearchResponse {
            edition: self.info.id.clone(),
            reference: None,
            results: Vec::new(),
            no_match: false,
        };
        if let Some(outcome) = parse_reference(catalog, query)
            && let Some(reference) = self.resolve_reference(catalog, outcome.reference)
        {
            response.reference = Some(reference);
            if outcome.complete {
                return response;
            }
        }
        let prepared = self.index.prepare(query);
        if prepared.is_empty() {
            return response;
        }
        response.results = self.text_hits(catalog, &prepared, limit);
        response.no_match = response.results.is_empty() && response.reference.is_none();
        response
    }

    fn resolve_reference(&self, catalog: &Catalog, r: ParsedReference) -> Option<ReferenceResult> {
        let book = &catalog.books[r.book];
        let last = self.last_verse(r.book, r.chapter)?;
        let (start, end) = match r.verse_start {
            Some(s) if s > last => return None,
            Some(s) => {
                let e = r
                    .verse_end
                    .unwrap_or(s)
                    .min(last)
                    .min(s + MAX_PASSAGE_VERSES - 1);
                (Some(s), (e > s).then_some(e))
            }
            None => (None, None),
        };
        let text = start.map(|s| {
            self.verses(r.book, r.chapter, s, end.unwrap_or(s))
                .into_iter()
                .map(|(_, t)| t)
                .collect::<Vec<_>>()
                .join(" ")
        });
        Some(ReferenceResult {
            book: book.code.clone(),
            book_name: book.name.clone(),
            chapter: r.chapter,
            verse_start: start,
            verse_end: end,
            label: format_label(&book.name, r.chapter, start, end),
            text,
        })
    }

    fn text_hits(
        &self,
        catalog: &Catalog,
        query: &PreparedQuery,
        limit: usize,
    ) -> Vec<ScriptureHit> {
        let hits = self.index.search(
            query,
            SearchOptions {
                limit: (limit * 3).max(30),
                ..SearchOptions::default()
            },
        );
        let long_query = query.len() >= 8;
        let mut spans: Vec<(Range<u32>, Score)> = hits
            .iter()
            .map(|hit| {
                let mut best = (hit.doc..hit.doc + 1, hit.score);
                if long_query && best.1.method != MatchMethod::Exact {
                    best = self.widen(query, best);
                }
                best
            })
            .collect();
        spans.sort_by(|a, b| {
            b.1.value
                .total_cmp(&a.1.value)
                .then(a.0.start.cmp(&b.0.start))
        });
        // Drop spans overlapping a better one (the same quotation seen twice).
        let mut kept: Vec<(Range<u32>, Score)> = Vec::new();
        for span in spans {
            if kept
                .iter()
                .all(|k| span.0.end <= k.0.start || span.0.start >= k.0.end)
            {
                kept.push(span);
            }
            if kept.len() == limit {
                break;
            }
        }
        kept.into_iter()
            .map(|(range, score)| self.hit(catalog, query, range, score))
            .collect()
    }

    /// Extend a hit to adjacent verses of the same chapter while that
    /// improves the evidence (quotations that cross a verse boundary).
    fn widen(
        &self,
        query: &PreparedQuery,
        (mut range, mut score): (Range<u32>, Score),
    ) -> (Range<u32>, Score) {
        for _ in 0..2 {
            let mut improved = false;
            for candidate in [
                range.start.saturating_sub(1)..range.end,
                range.start..range.end + 1,
            ] {
                if candidate == range || candidate.end as usize > self.keys.len() {
                    continue;
                }
                let first = self.keys[candidate.start as usize];
                let last = self.keys[candidate.end as usize - 1];
                if first.book != last.book || first.chapter != last.chapter {
                    continue;
                }
                let docs: Vec<u32> = candidate.clone().collect();
                let s = self.index.score_span(query, &docs);
                if s.value > score.value + 0.04 {
                    range = candidate;
                    score = s;
                    improved = true;
                }
            }
            if !improved {
                break;
            }
        }
        (range, score)
    }

    fn hit(
        &self,
        catalog: &Catalog,
        query: &PreparedQuery,
        range: Range<u32>,
        score: Score,
    ) -> ScriptureHit {
        let first = self.keys[range.start as usize];
        let last = self.keys[range.end as usize - 1];
        let book = &catalog.books[first.book as usize];
        let text = range
            .clone()
            .map(|i| self.texts[i as usize].as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let end = (last.verse > first.verse).then_some(last.verse);
        ScriptureHit {
            book: book.code.clone(),
            book_name: book.name.clone(),
            chapter: first.chapter,
            verse_start: first.verse,
            verse_end: last.verse,
            label: format_label(&book.name, first.chapter, Some(first.verse), end),
            edition: self.info.id.clone(),
            highlights: highlight_ranges(&text, &query.term_set),
            text,
            method: score.method,
            quality: score.quality(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::assets::FsAssets;
    use std::sync::OnceLock;

    fn fixtures() -> &'static (Catalog, BibleEdition, BibleEdition) {
        static CELL: OnceLock<(Catalog, BibleEdition, BibleEdition)> = OnceLock::new();
        CELL.get_or_init(|| {
            let assets = FsAssets::source_tree();
            let catalog = Catalog::load(&assets).unwrap();
            let web = BibleEdition::load(&assets, &catalog, "web").unwrap();
            let kjv = BibleEdition::load(&assets, &catalog, "kjv").unwrap();
            (catalog, web, kjv)
        })
    }

    #[test]
    fn loads_the_whole_edition() {
        let (catalog, web, _) = fixtures();
        assert!(web.keys.len() > 31_000);
        let john = catalog.book_index("JHN").unwrap();
        assert_eq!(web.last_verse(john, 3), Some(36));
        assert!(
            web.verses(john, 3, 16, 16)[0]
                .1
                .starts_with("For God so loved the world")
        );
    }

    /// Every bundled edition loads, has every book, keeps John 3:16, and
    /// finds that verse from its own wording (no edition is silently empty).
    #[test]
    fn every_bundled_edition_loads_and_searches() {
        let (catalog, _, _) = fixtures();
        let assets = FsAssets::source_tree();
        let john = catalog.book_index("JHN").unwrap();
        assert!(catalog.editions.len() >= 8);
        for info in &catalog.editions {
            let edition = BibleEdition::load(&assets, catalog, &info.id).unwrap();
            assert!(edition.keys.len() > 31_000, "{}", info.id);
            let text = edition.verses(john, 3, 16, 16)[0].1.to_owned();
            assert!(!text.contains(['[', ']', '*']), "{}: {text}", info.id);
            let r = edition.search(catalog, &text.to_lowercase(), 5);
            let top = &r.results[0];
            let covers = top.book == "JHN"
                && top.chapter == 3
                && (top.verse_start..=top.verse_end).contains(&16);
            assert!(
                covers && top.quality == MatchQuality::Strong,
                "{}: {}",
                info.id,
                top.label
            );
        }
    }

    #[test]
    fn explicit_reference_returns_the_passage() {
        let (catalog, web, _) = fixtures();
        let r = web.search(catalog, "1 Cor 13:4-5", 5);
        let reference = r.reference.unwrap();
        assert_eq!(reference.label, "1 Corinthians 13:4–5");
        assert!(reference.text.unwrap().contains("Love is patient"));
        assert!(
            r.results.is_empty(),
            "a complete reference skips text search"
        );
    }

    #[test]
    fn unannounced_quotation_finds_the_verse() {
        let (catalog, web, _) = fixtures();
        let r = web.search(
            catalog,
            "for god so loved the world that he gave his only born son",
            5,
        );
        let top = &r.results[0];
        assert_eq!(
            (top.book.as_str(), top.chapter, top.verse_start),
            ("JHN", 3, 16)
        );
        assert_eq!(top.method, MatchMethod::Exact);
        assert!(!top.highlights.is_empty());
    }

    #[test]
    fn quotation_from_another_translation_still_matches() {
        let (catalog, web, _) = fixtures();
        // KJV wording searched against WEB.
        let r = web.search(catalog, "the lord is my shepherd i shall not want", 5);
        let top = &r.results[0];
        assert_eq!(
            (top.book.as_str(), top.chapter, top.verse_start),
            ("PSA", 23, 1)
        );
        assert_eq!(top.method, MatchMethod::Partial);
        assert_ne!(top.quality, MatchQuality::Weak);
    }

    #[test]
    fn quotation_across_verses_widens_the_span() {
        let (catalog, _, kjv) = fixtures();
        let r = kjv.search(
            catalog,
            "come unto me all ye that labour and are heavy laden and I will give you rest take my yoke upon you",
            5,
        );
        let top = &r.results[0];
        assert_eq!((top.book.as_str(), top.chapter), ("MAT", 11));
        assert_eq!((top.verse_start, top.verse_end), (28, 29));
    }

    #[test]
    fn nonsense_abstains() {
        let (catalog, web, _) = fixtures();
        let r = web.search(
            catalog,
            "please remember to update the quarterly spreadsheet before friday",
            5,
        );
        assert!(r.results.is_empty());
        assert!(r.no_match);
    }
}
