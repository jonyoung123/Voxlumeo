//! Turns transcript text into proposals by querying the one native text
//! index (Scripture, books, hymns). Only actual local text is ever
//! proposed; weak evidence is dropped (abstain rather than guess).
//!
//! Live speech carries words around a quotation ("as Jesus said, … and
//! that's why"), which dilutes whole-query scores. The transcript is
//! therefore searched in overlapping word windows and the best evidence per
//! item is kept.

use std::collections::HashMap;

use crate::content::ContentState;
use crate::content::bible::{BibleEdition, MAX_PASSAGE_VERSES, ScriptureHit, format_label};
use crate::content::catalog::Catalog;
use crate::content::reference::{ParsedReference, find_references};
use crate::content::songs::SongMatchField;
use crate::presentation::content::{ContentKind, ContentRef};
use crate::text::index::{MatchMethod, MatchQuality};

use super::candidates::{
    Alternative, CandidateMethod, CandidateSource, MAX_ALTERNATIVES, Proposal,
};

/// What the operator asked the engine to look for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    pub music: bool,
    pub scripture: bool,
    pub books: bool,
}

impl Default for Focus {
    fn default() -> Self {
        Self {
            music: true,
            scripture: true,
            books: true,
        }
    }
}

impl Focus {
    pub fn any(&self) -> bool {
        self.music || self.scripture || self.books
    }
}

const WINDOW_WORDS: usize = 12;
const WINDOW_STRIDE: usize = 6;
const MIN_WINDOW_WORDS: usize = 5;
const MAX_WINDOWS: usize = 10;
const HEARD_CHARS: usize = 240;
const PER_SEARCH: usize = 4;

/// Overlapping word windows over the transcript (bounded).
pub fn word_windows(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < MIN_WINDOW_WORDS {
        return Vec::new();
    }
    if words.len() <= WINDOW_WORDS + 2 {
        return vec![words.join(" ")];
    }
    let mut out = Vec::new();
    let mut start = 0;
    loop {
        let end = (start + WINDOW_WORDS).min(words.len());
        out.push(words[start..end].join(" "));
        if end == words.len() {
            break;
        }
        start += WINDOW_STRIDE;
        if start + MIN_WINDOW_WORDS > words.len() {
            break;
        }
    }
    // Keep the most recent windows when the text is long.
    if out.len() > MAX_WINDOWS {
        out.drain(..out.len() - MAX_WINDOWS);
    }
    out
}

fn method_of(method: MatchMethod) -> Option<CandidateMethod> {
    match method {
        MatchMethod::Exact => Some(CandidateMethod::Exact),
        MatchMethod::Partial => Some(CandidateMethod::Partial),
        MatchMethod::Approximate => Some(CandidateMethod::Approximate),
        MatchMethod::Keyword => None,
    }
}

fn accept(method: MatchMethod, quality: MatchQuality) -> bool {
    method != MatchMethod::Keyword && quality >= MatchQuality::Good
}

fn heard(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= HEARD_CHARS {
        return trimmed.to_owned();
    }
    let tail: String = trimmed
        .chars()
        .rev()
        .take(HEARD_CHARS)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{}", tail.trim_start())
}

fn rank_key(method: CandidateMethod, quality: MatchQuality) -> (MatchQuality, u8) {
    let m = match method {
        CandidateMethod::Recording | CandidateMethod::Reference | CandidateMethod::Exact => 3,
        CandidateMethod::Partial => 2,
        CandidateMethod::Approximate => 1,
    };
    (quality, m)
}

/// Keep the strongest proposal per item key.
fn keep_best(map: &mut HashMap<String, Proposal>, key: String, proposal: Proposal) {
    match map.get(&key) {
        Some(existing)
            if rank_key(existing.method, existing.quality)
                >= rank_key(proposal.method, proposal.quality) => {}
        _ => {
            map.insert(key, proposal);
        }
    }
}

pub struct Matcher<'a> {
    pub content: &'a ContentState,
    pub focus: Focus,
    pub edition: &'a str,
}

impl Matcher<'_> {
    /// Match a finished utterance.
    pub fn propose(&self, transcript: &str) -> Vec<Proposal> {
        self.propose_text(transcript, false)
    }

    /// Match a partial transcript of speech still in progress.
    pub fn propose_partial(&self, transcript: &str) -> Vec<Proposal> {
        self.propose_text(transcript, true)
    }

    fn propose_text(&self, transcript: &str, partial: bool) -> Vec<Proposal> {
        let heard_text = heard(transcript);
        let windows = word_windows(transcript);
        let mut out = Vec::new();
        if self.focus.scripture {
            out.extend(self.scripture(transcript, &windows, &heard_text, partial));
        }
        if self.focus.books && !windows.is_empty() {
            out.extend(self.books(&windows, &heard_text));
        }
        if self.focus.music && !windows.is_empty() {
            out.extend(self.songs(&windows, &heard_text));
        }
        out
    }

    /// Only explicitly spoken references ("John chapter three verse
    /// sixteen"). Cheap (no text search), so it runs on every partial
    /// transcript, however short: a called reference shows up while the
    /// pastor is still speaking, not after the sentence ends.
    pub fn references(&self, transcript: &str) -> Vec<Proposal> {
        if !self.focus.scripture {
            return Vec::new();
        }
        let (Ok(catalog), Ok(edition)) =
            (self.content.catalog(), self.content.edition(self.edition))
        else {
            return Vec::new();
        };
        let heard_text = heard(transcript);
        let mut best: HashMap<String, Proposal> = HashMap::new();
        self.reference_proposals(&catalog, &edition, transcript, &heard_text, true, &mut best);
        best.into_values().collect()
    }

    fn reference_proposals(
        &self,
        catalog: &Catalog,
        edition: &BibleEdition,
        transcript: &str,
        heard_text: &str,
        partial: bool,
        best: &mut HashMap<String, Proposal>,
    ) {
        let found = find_references(catalog, transcript);
        let found = if partial {
            settled_references(catalog, transcript, found)
        } else {
            found
        };
        for r in found.into_iter().take(3) {
            if let Some(p) = reference_proposal(catalog, edition, self.edition, r, heard_text) {
                keep_best(best, format!("ref:{}", p.title), p);
            }
        }
    }

    fn scripture(
        &self,
        transcript: &str,
        windows: &[String],
        heard_text: &str,
        partial: bool,
    ) -> Vec<Proposal> {
        let (Ok(catalog), Ok(edition)) =
            (self.content.catalog(), self.content.edition(self.edition))
        else {
            return Vec::new();
        };
        let mut best: HashMap<String, Proposal> = HashMap::new();
        self.reference_proposals(
            &catalog, &edition, transcript, heard_text, partial, &mut best,
        );
        let mut hits: Vec<ScriptureHit> = Vec::new();
        for window in windows {
            hits.extend(edition.search(&catalog, window, PER_SEARCH).results);
        }
        hits.retain(|h| accept(h.method, h.quality));
        hits.sort_by(|a, b| {
            b.quality
                .cmp(&a.quality)
                .then(method_strength(b.method).cmp(&method_strength(a.method)))
        });
        // Collapse the same passage seen in several windows.
        let mut unique: Vec<ScriptureHit> = Vec::new();
        for hit in hits {
            if !unique.iter().any(|u| {
                u.book == hit.book
                    && u.chapter == hit.chapter
                    && u.verse_start <= hit.verse_end
                    && hit.verse_start <= u.verse_end
            }) {
                unique.push(hit);
            }
        }
        if let Some((first, rest)) = unique.split_first() {
            let alternatives = rest
                .iter()
                .take(MAX_ALTERNATIVES)
                .map(|h| Alternative {
                    title: scripture_title(&h.label, self.edition),
                    excerpt: h.text.clone(),
                    quality: h.quality,
                    content: scripture_ref(self.edition, h),
                })
                .collect();
            if let Some(method) = method_of(first.method) {
                let p = Proposal {
                    kind: ContentKind::Scripture,
                    source: CandidateSource::LocalText,
                    title: scripture_title(&first.label, self.edition),
                    subtitle: "Scripture".into(),
                    excerpt: first.text.clone(),
                    highlights: first.highlights.clone(),
                    heard: heard_text.to_owned(),
                    method,
                    quality: first.quality,
                    content: scripture_ref(self.edition, first),
                    alternatives,
                };
                keep_best(&mut best, format!("text:{}", p.title), p);
            }
        }
        best.into_values().collect()
    }

    fn books(&self, windows: &[String], heard_text: &str) -> Vec<Proposal> {
        let Ok(library) = self.content.books() else {
            return Vec::new();
        };
        let mut best: HashMap<String, Proposal> = HashMap::new();
        for window in windows {
            for hit in library.search(window, None, PER_SEARCH) {
                if !accept(hit.method, hit.quality) {
                    continue;
                }
                let Some(method) = method_of(hit.method) else {
                    continue;
                };
                let key = format!("{}:{}:{}", hit.book_id, hit.chapter, hit.paragraph);
                let subtitle = if hit.author.is_empty() {
                    hit.chapter_title.clone()
                } else {
                    format!("{} · {}", hit.author, hit.chapter_title)
                };
                keep_best(
                    &mut best,
                    key,
                    Proposal {
                        kind: ContentKind::Book,
                        source: CandidateSource::LocalText,
                        title: hit.title.clone(),
                        subtitle,
                        excerpt: hit.excerpt.clone(),
                        highlights: hit.highlights.clone(),
                        heard: heard_text.to_owned(),
                        method,
                        quality: hit.quality,
                        content: ContentRef::Book {
                            book_id: hit.book_id.clone(),
                            chapter: hit.chapter as u32,
                            paragraph_start: hit.paragraph as u32,
                            paragraph_end: hit.paragraph as u32,
                        },
                        alternatives: Vec::new(),
                    },
                );
            }
        }
        top(best, 2)
    }

    fn songs(&self, windows: &[String], heard_text: &str) -> Vec<Proposal> {
        let Ok(library) = self.content.songs() else {
            return Vec::new();
        };
        let mut best: HashMap<String, Proposal> = HashMap::new();
        for window in windows {
            for hit in library.search(window, PER_SEARCH) {
                // A title said in passing is weaker evidence than sung lines.
                let ok = match hit.matched_on {
                    SongMatchField::Lyrics => accept(hit.method, hit.quality),
                    SongMatchField::Title => hit.quality == MatchQuality::Strong,
                };
                let Some(method) = method_of(hit.method).filter(|_| ok) else {
                    continue;
                };
                let mut subtitle = hit.authors.join(", ");
                if let Some(label) = &hit.section_label {
                    if !subtitle.is_empty() {
                        subtitle.push_str(" · ");
                    }
                    subtitle.push_str(label);
                }
                keep_best(
                    &mut best,
                    hit.song_id.clone(),
                    Proposal {
                        kind: ContentKind::Song,
                        source: CandidateSource::LocalText,
                        title: hit.title.clone(),
                        subtitle,
                        excerpt: hit.excerpt.clone(),
                        highlights: hit.highlights.clone(),
                        heard: heard_text.to_owned(),
                        method,
                        quality: hit.quality,
                        content: ContentRef::Song {
                            song_id: hit.song_id.clone(),
                            lines_per_block: None,
                        },
                        alternatives: Vec::new(),
                    },
                );
            }
        }
        top(best, 2)
    }
}

/// In a partial transcript the last word may still be being spoken: "verse
/// six…" can be the start of "sixteen". A reference that changes when the
/// last word is dropped is not settled yet: one with a verse falls back to
/// its chapter (which the verse card replaces once heard in full), and a
/// chapter-only one waits for the next partial.
fn settled_references(
    catalog: &Catalog,
    transcript: &str,
    found: Vec<ParsedReference>,
) -> Vec<ParsedReference> {
    let trimmed = transcript
        .trim_end()
        .rsplit_once(char::is_whitespace)
        .map(|(head, _)| head)
        .unwrap_or("");
    let stable = find_references(catalog, trimmed);
    found
        .into_iter()
        .filter_map(|r| {
            if stable.contains(&r) {
                Some(r)
            } else if r.verse_start.is_some() {
                Some(ParsedReference {
                    verse_start: None,
                    verse_end: None,
                    ..r
                })
            } else {
                None
            }
        })
        .collect()
}

fn top(best: HashMap<String, Proposal>, n: usize) -> Vec<Proposal> {
    let mut items: Vec<Proposal> = best.into_values().collect();
    items.sort_by_key(|a| std::cmp::Reverse(rank_key(a.method, a.quality)));
    items.truncate(n);
    items
}

fn method_strength(method: MatchMethod) -> u8 {
    match method {
        MatchMethod::Exact => 3,
        MatchMethod::Partial => 2,
        MatchMethod::Approximate => 1,
        MatchMethod::Keyword => 0,
    }
}

fn scripture_title(label: &str, edition: &str) -> String {
    format!("{label} ({})", edition.to_uppercase())
}

fn scripture_ref(edition: &str, hit: &ScriptureHit) -> ContentRef {
    ContentRef::Scripture {
        edition: edition.to_owned(),
        book: hit.book.clone(),
        chapter: hit.chapter,
        verse_start: hit.verse_start,
        verse_end: hit.verse_end,
    }
}

/// An explicitly spoken reference ("John three sixteen"). Chapter-only
/// references propose the opening verses of the chapter.
fn reference_proposal(
    catalog: &Catalog,
    edition: &BibleEdition,
    edition_id: &str,
    r: crate::content::reference::ParsedReference,
    heard_text: &str,
) -> Option<Proposal> {
    let book = catalog.books.get(r.book)?;
    let last = edition.last_verse(r.book, r.chapter)?;
    let (start, end, quality) = match r.verse_start {
        Some(s) if s > last => return None,
        Some(s) => {
            let e = r
                .verse_end
                .unwrap_or(s)
                .clamp(s, last)
                .min(s + MAX_PASSAGE_VERSES - 1);
            (s, e, MatchQuality::Strong)
        }
        None => (1, last.min(3), MatchQuality::Good),
    };
    let text = edition
        .verses(r.book, r.chapter, start, end)
        .into_iter()
        .map(|(_, t)| t)
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        return None;
    }
    let label = match r.verse_start {
        Some(_) => format_label(
            &book.name,
            r.chapter,
            Some(start),
            (end > start).then_some(end),
        ),
        None => format_label(&book.name, r.chapter, None, None),
    };
    Some(Proposal {
        kind: ContentKind::Scripture,
        source: CandidateSource::LocalText,
        title: scripture_title(&label, edition_id),
        subtitle: if r.verse_start.is_some() {
            "Spoken reference".into()
        } else {
            "Spoken reference · chapter".into()
        },
        excerpt: text,
        highlights: Vec::new(),
        heard: heard_text.to_owned(),
        method: CandidateMethod::Reference,
        quality,
        content: ContentRef::Scripture {
            edition: edition_id.to_owned(),
            book: book.code.clone(),
            chapter: r.chapter,
            verse_start: start,
            verse_end: end,
        },
        alternatives: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::content::assets::FsAssets;

    fn content() -> ContentState {
        ContentState::new(Arc::new(FsAssets::source_tree()), None)
    }

    #[test]
    fn windows_overlap_and_stay_bounded() {
        assert!(word_windows("too short here").is_empty());
        assert_eq!(word_windows("one two three four five six").len(), 1);
        let long: String = (0..200).map(|i| format!("w{i} ")).collect();
        let windows = word_windows(&long);
        assert_eq!(windows.len(), MAX_WINDOWS);
        assert!(windows.last().unwrap().ends_with("w199"));
    }

    #[test]
    fn finds_an_unannounced_quotation_inside_surrounding_speech() {
        let content = content();
        let matcher = Matcher {
            content: &content,
            focus: Focus::default(),
            edition: "web",
        };
        let said = "and this is the heart of it church for God so loved the world that he gave his one and only son that whoever believes in him should not perish and that is why we are here this morning";
        let proposals = matcher.propose(said);
        let top = proposals
            .iter()
            .find(|p| p.kind == ContentKind::Scripture)
            .expect("a scripture proposal");
        match &top.content {
            ContentRef::Scripture {
                book,
                chapter,
                verse_start,
                ..
            } => {
                assert_eq!((book.as_str(), *chapter, *verse_start), ("JHN", 3, 16));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(top.quality >= MatchQuality::Good);
        assert!(top.excerpt.contains("world"));
    }

    #[test]
    fn spoken_references_resolve_to_actual_text() {
        let content = content();
        let matcher = Matcher {
            content: &content,
            focus: Focus {
                music: false,
                scripture: true,
                books: false,
            },
            edition: "kjv",
        };
        let proposals =
            matcher.propose("please turn with me to first Corinthians thirteen verse four");
        let p = proposals
            .iter()
            .find(|p| p.method == CandidateMethod::Reference)
            .expect("reference");
        assert!(p.title.starts_with("1 Corinthians 13:4"));
        assert!(p.excerpt.to_lowercase().contains("charity"));
    }

    #[test]
    fn abstains_on_ordinary_speech_and_respects_focus() {
        let content = content();
        let matcher = Matcher {
            content: &content,
            focus: Focus::default(),
            edition: "web",
        };
        assert!(
            matcher
                .propose("good morning everyone please remember the car park is closed after the second service today")
                .is_empty()
        );
        let books_only = Matcher {
            content: &content,
            focus: Focus {
                music: false,
                scripture: false,
                books: true,
            },
            edition: "web",
        };
        assert!(
            books_only
                .propose("for God so loved the world that he gave his one and only son")
                .iter()
                .all(|p| p.kind == ContentKind::Book)
        );
    }

    #[test]
    fn matches_sung_hymn_lines() {
        let content = content();
        let matcher = Matcher {
            content: &content,
            focus: Focus {
                music: true,
                scripture: false,
                books: false,
            },
            edition: "web",
        };
        let proposals =
            matcher.propose("amazing grace how sweet the sound that saved a wretch like me");
        assert!(proposals.iter().any(
            |p| p.kind == ContentKind::Song && p.title.to_lowercase().contains("amazing grace")
        ));
    }
}
