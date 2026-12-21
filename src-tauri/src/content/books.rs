//! Book library: bundled public-domain books plus authorised imports (TXT,
//! DRM-free EPUB). Passages are paragraphs with stable chapter/paragraph
//! positions; no print page numbers are inferred (AGENTS.md §9). Search only
//! ever returns indexed text, so out-of-corpus quotations produce no match.

use serde::{Deserialize, Serialize};

use super::ContentSource;
use super::epub;
use crate::errors::{AppError, AppResult};
use crate::text::index::{MatchMethod, MatchQuality, SearchOptions, TextIndex, highlight_ranges};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookChapter {
    pub title: String,
    pub paragraphs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookMeta {
    pub id: String,
    pub title: String,
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
    pub rights: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(default)]
    pub source: ContentSource,
    #[serde(default)]
    pub chapter_count: usize,
    #[serde(default)]
    pub paragraph_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookDoc {
    #[serde(flatten)]
    pub meta: BookMeta,
    pub chapters: Vec<BookChapter>,
}

#[derive(Debug, Clone, Default)]
pub struct ImportHints {
    pub title: Option<String>,
    pub author: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookChapterView {
    pub book: BookMeta,
    pub chapter: usize,
    pub title: String,
    pub paragraphs: Vec<String>,
    pub chapter_titles: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookHit {
    pub book_id: String,
    pub title: String,
    pub author: String,
    pub chapter: usize,
    pub chapter_title: String,
    pub paragraph: usize,
    /// The matching paragraph, or a window of it ("…" marks cuts).
    pub excerpt: String,
    pub highlights: Vec<[u32; 2]>,
    pub method: MatchMethod,
    pub quality: MatchQuality,
}

pub struct BookLibrary {
    books: Vec<BookDoc>,
    index: TextIndex,
    doc_map: Vec<(usize, usize, usize)>,
}

const EXCERPT_UNITS: usize = 600;

impl BookLibrary {
    pub fn new(mut books: Vec<BookDoc>) -> Self {
        books.sort_by(|a, b| {
            a.meta
                .title
                .to_lowercase()
                .cmp(&b.meta.title.to_lowercase())
        });
        let mut doc_map = Vec::new();
        let mut texts: Vec<&str> = Vec::new();
        for (bi, book) in books.iter().enumerate() {
            for (ci, chapter) in book.chapters.iter().enumerate() {
                for (pi, paragraph) in chapter.paragraphs.iter().enumerate() {
                    doc_map.push((bi, ci, pi));
                    texts.push(paragraph);
                }
            }
        }
        let index = TextIndex::build(texts);
        Self {
            books,
            index,
            doc_map,
        }
    }

    pub fn metas(&self) -> Vec<BookMeta> {
        self.books.iter().map(|b| b.meta.clone()).collect()
    }

    pub fn get(&self, id: &str) -> Option<&BookDoc> {
        self.books.iter().find(|b| b.meta.id == id)
    }

    pub fn books(&self) -> &[BookDoc] {
        &self.books
    }

    pub fn chapter_view(&self, id: &str, chapter: usize) -> AppResult<BookChapterView> {
        let book = self.get(id).ok_or(AppError::NotFound("book"))?;
        let ch = book
            .chapters
            .get(chapter)
            .ok_or(AppError::NotFound("chapter"))?;
        Ok(BookChapterView {
            book: book.meta.clone(),
            chapter,
            title: ch.title.clone(),
            paragraphs: ch.paragraphs.clone(),
            chapter_titles: book.chapters.iter().map(|c| c.title.clone()).collect(),
        })
    }

    pub fn search(&self, query: &str, book_id: Option<&str>, limit: usize) -> Vec<BookHit> {
        let prepared = self.index.prepare(query);
        let options = SearchOptions {
            limit: if book_id.is_some() { 400 } else { limit * 2 },
            ..SearchOptions::default()
        };
        self.index
            .search(&prepared, options)
            .into_iter()
            .filter_map(|hit| {
                let (bi, ci, pi) = self.doc_map[hit.doc as usize];
                let book = &self.books[bi];
                if book_id.is_some_and(|id| id != book.meta.id) {
                    return None;
                }
                let paragraph = &book.chapters[ci].paragraphs[pi];
                let highlights = highlight_ranges(paragraph, &prepared.term_set);
                let (excerpt, highlights) = excerpt_window(paragraph, highlights);
                Some(BookHit {
                    book_id: book.meta.id.clone(),
                    title: book.meta.title.clone(),
                    author: book.meta.author.clone(),
                    chapter: ci,
                    chapter_title: book.chapters[ci].title.clone(),
                    paragraph: pi,
                    excerpt,
                    highlights,
                    method: hit.score.method,
                    quality: hit.score.quality(),
                })
            })
            .take(limit)
            .collect()
    }
}

/// Cut long paragraphs to a window around the evidence, shifting highlight
/// ranges (UTF-16 units) to match.
fn excerpt_window(text: &str, highlights: Vec<[u32; 2]>) -> (String, Vec<[u32; 2]>) {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() <= EXCERPT_UNITS {
        return (text.to_owned(), highlights);
    }
    let anchor = highlights.first().map(|h| h[0] as usize).unwrap_or(0);
    let mut start = anchor.saturating_sub(EXCERPT_UNITS / 4);
    let mut end = (start + EXCERPT_UNITS).min(units.len());
    start = end.saturating_sub(EXCERPT_UNITS).min(start);
    // Do not split a surrogate pair.
    while start > 0 && (0xDC00..0xE000).contains(&units[start]) {
        start -= 1;
    }
    while end < units.len() && (0xDC00..0xE000).contains(&units[end]) {
        end += 1;
    }
    let prefix = if start > 0 { "… " } else { "" };
    let suffix = if end < units.len() { " …" } else { "" };
    let body = String::from_utf16_lossy(&units[start..end]);
    let shift = prefix.encode_utf16().count() as i64 - start as i64;
    let shifted = highlights
        .into_iter()
        .filter(|h| h[0] as usize >= start && h[1] as usize <= end)
        .map(|h| [(h[0] as i64 + shift) as u32, (h[1] as i64 + shift) as u32])
        .collect();
    (format!("{prefix}{body}{suffix}"), shifted)
}

const MAX_PARAGRAPHS: usize = 60_000;
const MAX_PARAGRAPH_CHARS: usize = 20_000;

fn finish(
    id: String,
    meta: (String, String, Option<String>),
    chapters: Vec<BookChapter>,
) -> AppResult<BookDoc> {
    let chapters: Vec<BookChapter> = chapters
        .into_iter()
        .map(|mut c| {
            c.paragraphs.retain(|p| !p.trim().is_empty());
            c
        })
        .filter(|c| !c.paragraphs.is_empty())
        .collect();
    let paragraph_count: usize = chapters.iter().map(|c| c.paragraphs.len()).sum();
    if paragraph_count == 0 {
        return Err(AppError::Unsupported(
            "No readable text was found in the file",
        ));
    }
    if paragraph_count > MAX_PARAGRAPHS {
        return Err(AppError::TooLarge(
            "The book is longer than Voxlumeo supports",
        ));
    }
    if chapters
        .iter()
        .flat_map(|c| &c.paragraphs)
        .any(|p| p.chars().count() > MAX_PARAGRAPH_CHARS)
    {
        return Err(AppError::Unsupported(
            "The file has no paragraph breaks Voxlumeo can use",
        ));
    }
    let (title, author, language) = meta;
    Ok(BookDoc {
        meta: BookMeta {
            id,
            title,
            author,
            translator: None,
            language,
            year: None,
            edition: Some("Imported by the user".to_owned()),
            rights: "Imported by the user, who confirmed they may use and display it".to_owned(),
            source_url: None,
            source: ContentSource::Imported,
            chapter_count: chapters.len(),
            paragraph_count,
        },
        chapters,
    })
}

fn clean_hint(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().chars().take(200).collect::<String>())
        .filter(|v| !v.is_empty())
}

pub fn book_from_epub(id: String, bytes: Vec<u8>, hints: ImportHints) -> AppResult<BookDoc> {
    let text = epub::extract(bytes)?;
    let title = clean_hint(hints.title)
        .or(text.title)
        .unwrap_or_else(|| "Untitled book".to_owned());
    let author = clean_hint(hints.author)
        .or(text.author)
        .unwrap_or_else(|| "Unknown author".to_owned());
    finish(id, (title, author, text.language), text.chapters)
}

fn is_heading(line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() || line.chars().count() > 80 {
        return false;
    }
    let lower = line.to_lowercase();
    let first = lower.split_whitespace().next().unwrap_or("");
    if matches!(
        first,
        "chapter"
            | "book"
            | "part"
            | "section"
            | "preface"
            | "introduction"
            | "prologue"
            | "epilogue"
    ) {
        return true;
    }
    let letters: Vec<char> = line.chars().filter(|c| c.is_alphabetic()).collect();
    letters.len() >= 3 && letters.iter().all(|c| c.is_uppercase())
}

/// Plain text: Project Gutenberg boilerplate is removed when present,
/// headings are isolated short lines ("CHAPTER IV", all-caps titles) and
/// paragraphs are separated by blank lines.
pub fn book_from_text(id: String, text: &str, hints: ImportHints) -> AppResult<BookDoc> {
    let mut body = text.replace("\r\n", "\n").replace('\r', "\n");
    if let Some(start) = body.find("*** START OF")
        && let Some(nl) = body[start..].find('\n')
    {
        body = body[start + nl + 1..].to_owned();
    }
    if let Some(end) = body.find("*** END OF") {
        body.truncate(end);
    }
    let blocks: Vec<Vec<&str>> = body
        .split("\n\n")
        .map(|b| {
            b.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|b| !b.is_empty())
        .collect();
    let lines_total: usize = blocks.iter().map(|b| b.len()).sum();
    // One paragraph per line when the file has almost no blank lines.
    let per_line = blocks.len() * 20 < lines_total;

    let mut chapters: Vec<BookChapter> = Vec::new();
    let mut current = BookChapter {
        title: "Opening".to_owned(),
        paragraphs: Vec::new(),
    };
    let push_paragraph =
        |current: &mut BookChapter, chapters: &mut Vec<BookChapter>, block: &[&str]| {
            if block.len() == 1 && is_heading(block[0]) {
                if !current.paragraphs.is_empty() {
                    chapters.push(std::mem::replace(
                        current,
                        BookChapter {
                            title: String::new(),
                            paragraphs: Vec::new(),
                        },
                    ));
                }
                current.title = block[0].to_owned();
            } else {
                current.paragraphs.push(block.join(" "));
            }
        };
    for block in &blocks {
        if per_line {
            for line in block {
                push_paragraph(&mut current, &mut chapters, &[line]);
            }
        } else {
            push_paragraph(&mut current, &mut chapters, block);
        }
    }
    if !current.paragraphs.is_empty() {
        chapters.push(current);
    }
    for (i, chapter) in chapters.iter_mut().enumerate() {
        if chapter.title.is_empty() {
            chapter.title = format!("Section {}", i + 1);
        }
    }
    let title = clean_hint(hints.title).unwrap_or_else(|| "Untitled book".to_owned());
    let author = clean_hint(hints.author).unwrap_or_else(|| "Unknown author".to_owned());
    finish(id, (title, author, None), chapters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::assets::{ContentAssets, FsAssets};

    fn bundled() -> BookLibrary {
        let assets = FsAssets::source_tree();
        let docs = ["orthodoxy", "imitation-of-christ"]
            .iter()
            .map(|id| {
                let bytes = assets.read(&format!("data/books/{id}.json")).unwrap();
                let mut doc: BookDoc = serde_json::from_slice(&bytes).unwrap();
                doc.meta.source = ContentSource::Bundled;
                doc
            })
            .collect();
        BookLibrary::new(docs)
    }

    #[test]
    fn indexed_quotation_returns_its_real_paragraph() {
        let lib = bundled();
        let hits = lib.search("the madman is not the man who has lost his reason", None, 5);
        let top = &hits[0];
        assert_eq!(top.book_id, "orthodoxy");
        assert!(top.chapter_title.contains("Maniac"));
        assert!(matches!(
            top.method,
            MatchMethod::Exact | MatchMethod::Partial
        ));
        let view = lib.chapter_view(&top.book_id, top.chapter).unwrap();
        assert!(view.paragraphs[top.paragraph].contains("lost his reason"));
    }

    #[test]
    fn out_of_corpus_quotation_has_no_match() {
        let lib = bundled();
        assert!(
            lib.search(
                "it was the best of times it was the worst of times it was the age of wisdom",
                None,
                5
            )
            .is_empty()
        );
    }

    #[test]
    fn search_can_be_scoped_to_one_book() {
        let lib = bundled();
        let hits = lib.search("vanity", Some("imitation-of-christ"), 5);
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|h| h.book_id == "imitation-of-christ"));
    }

    #[test]
    fn excerpt_window_keeps_highlights_aligned() {
        let text = format!("{}needle here{}", "a ".repeat(400), " b".repeat(400));
        let start = text.find("needle").unwrap() as u32;
        let (excerpt, hl) = excerpt_window(&text, vec![[start, start + 6]]);
        assert!(excerpt.starts_with("… "));
        let units: Vec<u16> = excerpt.encode_utf16().collect();
        assert_eq!(
            String::from_utf16(&units[hl[0][0] as usize..hl[0][1] as usize]).unwrap(),
            "needle"
        );
    }

    #[test]
    fn text_import_detects_headings_and_strips_gutenberg_boilerplate() {
        let text = "Header junk\n*** START OF THE PROJECT GUTENBERG EBOOK X ***\n\nCHAPTER I\n\nFirst paragraph\nwraps here.\n\nSecond paragraph.\n\nCHAPTER II\n\nThird.\n*** END OF THE PROJECT GUTENBERG EBOOK X ***\nlicence";
        let doc = book_from_text(
            "imp-1".into(),
            text,
            ImportHints {
                title: Some("X".into()),
                author: None,
            },
        )
        .unwrap();
        assert_eq!(doc.chapters.len(), 2);
        assert_eq!(doc.chapters[0].title, "CHAPTER I");
        assert_eq!(
            doc.chapters[0].paragraphs,
            vec!["First paragraph wraps here.", "Second paragraph."]
        );
        assert_eq!(doc.meta.author, "Unknown author");
        assert!(
            !doc.chapters
                .iter()
                .flat_map(|c| &c.paragraphs)
                .any(|p| p.contains("licence"))
        );
    }

    #[test]
    fn epub_import_uses_metadata_unless_hinted() {
        let doc = book_from_epub(
            "imp-2".into(),
            crate::content::epub::tests::sample_epub(),
            ImportHints::default(),
        )
        .unwrap();
        assert_eq!(doc.meta.title, "A Small Test Book");
        assert_eq!(doc.meta.source, ContentSource::Imported);
        assert!(book_from_text("x".into(), "   ", ImportHints::default()).is_err());
    }
}
