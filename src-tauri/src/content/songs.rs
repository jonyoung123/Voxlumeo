//! Local hymn and song library: bundled public-domain hymns plus songs the
//! user imports (TXT, LRC or CCLI SongSelect files). Lyric phrase search runs over sections so a
//! sung line finds its song; title search covers "I know what it's called".
//! LRCLIB is never assumed to offer reverse phrase search (AGENTS.md §7).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::lrc::{TimedLine, parse_lrc};
use super::{ContentSource, MAX_IMPORT_LINE_CHARS};
use crate::errors::{AppError, AppResult};
use crate::text::index::{MatchMethod, MatchQuality, SearchOptions, TextIndex, highlight_ranges};
use crate::text::normalize::terms;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SectionKind {
    Verse,
    Chorus,
    Bridge,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongSection {
    pub id: String,
    pub label: String,
    pub kind: SectionKind,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    #[serde(default)]
    pub year: Option<i32>,
    pub rights: String,
    #[serde(default)]
    pub source: ContentSource,
    pub sections: Vec<SongSection>,
    /// Section ids in performance order (refrains repeat). Empty = as listed.
    #[serde(default)]
    pub order: Vec<String>,
    /// Timed lines from an imported LRC file, kept for later synchronisation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timed_lines: Option<Vec<TimedLine>>,
    /// Writers, copyright and licence numbers to show with the lyrics
    /// (CCLI SongSelect imports). Absent for other songs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit: Option<String>,
}

impl Song {
    /// Sections in performance order.
    pub fn arrangement(&self) -> Vec<&SongSection> {
        if self.order.is_empty() {
            return self.sections.iter().collect();
        }
        self.order
            .iter()
            .filter_map(|id| self.sections.iter().find(|s| &s.id == id))
            .collect()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongSummary {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub source: ContentSource,
    pub section_count: usize,
    pub has_timing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SongMatchField {
    Title,
    Lyrics,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongHit {
    pub song_id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub matched_on: SongMatchField,
    pub section_id: Option<String>,
    pub section_label: Option<String>,
    /// Section lines joined with "\n"; highlights index into this string.
    pub excerpt: String,
    pub highlights: Vec<[u32; 2]>,
    pub method: MatchMethod,
    pub quality: MatchQuality,
}

#[derive(Deserialize)]
struct HymnFile {
    songs: Vec<Song>,
}

pub fn parse_bundled(bytes: &[u8]) -> AppResult<Vec<Song>> {
    let file: HymnFile = serde_json::from_slice(bytes)?;
    Ok(file
        .songs
        .into_iter()
        .map(|mut s| {
            s.source = ContentSource::Bundled;
            s
        })
        .collect())
}

pub struct SongLibrary {
    songs: Vec<Song>,
    index: TextIndex,
    doc_map: Vec<(usize, usize)>,
}

impl SongLibrary {
    pub fn new(mut songs: Vec<Song>) -> Self {
        songs.sort_by_key(|a| a.title.to_lowercase());
        let mut doc_map = Vec::new();
        let mut texts = Vec::new();
        for (si, song) in songs.iter().enumerate() {
            for (ci, section) in song.sections.iter().enumerate() {
                doc_map.push((si, ci));
                texts.push(section.lines.join("\n"));
            }
        }
        Self {
            index: TextIndex::build(texts),
            songs,
            doc_map,
        }
    }

    pub fn summaries(&self) -> Vec<SongSummary> {
        self.songs
            .iter()
            .map(|s| SongSummary {
                id: s.id.clone(),
                title: s.title.clone(),
                authors: s.authors.clone(),
                source: s.source,
                section_count: s.sections.len(),
                has_timing: s.timed_lines.is_some(),
            })
            .collect()
    }

    pub fn get(&self, id: &str) -> Option<&Song> {
        self.songs.iter().find(|s| s.id == id)
    }

    pub fn songs(&self) -> &[Song] {
        &self.songs
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<SongHit> {
        let query_terms: Vec<String> = terms(query);
        if query_terms.is_empty() {
            return Vec::new();
        }
        let term_set: HashSet<String> = query_terms.iter().cloned().collect();
        let mut hits: Vec<(f32, SongHit)> = Vec::new();
        let mut seen = HashSet::new();

        // Title matches first: every query word appears in the title.
        for song in &self.songs {
            let title_terms: HashSet<String> = terms(&song.title).into_iter().collect();
            if term_set.iter().all(|t| title_terms.contains(t)) {
                seen.insert(song.id.clone());
                let excerpt = song
                    .arrangement()
                    .first()
                    .map(|s| s.lines.join("\n"))
                    .unwrap_or_default();
                hits.push((
                    2.0,
                    SongHit {
                        song_id: song.id.clone(),
                        title: song.title.clone(),
                        authors: song.authors.clone(),
                        matched_on: SongMatchField::Title,
                        section_id: None,
                        section_label: None,
                        excerpt,
                        highlights: Vec::new(),
                        method: MatchMethod::Keyword,
                        quality: MatchQuality::Strong,
                    },
                ));
            }
        }

        let prepared = self.index.prepare(query);
        for hit in self.index.search(
            &prepared,
            SearchOptions {
                limit: 60,
                ..SearchOptions::default()
            },
        ) {
            let (si, ci) = self.doc_map[hit.doc as usize];
            let song = &self.songs[si];
            if !seen.insert(song.id.clone()) {
                continue;
            }
            let section = &song.sections[ci];
            let excerpt = section.lines.join("\n");
            hits.push((
                hit.score.value,
                SongHit {
                    song_id: song.id.clone(),
                    title: song.title.clone(),
                    authors: song.authors.clone(),
                    matched_on: SongMatchField::Lyrics,
                    section_id: Some(section.id.clone()),
                    section_label: Some(section.label.clone()),
                    highlights: highlight_ranges(&excerpt, &prepared.term_set),
                    excerpt,
                    method: hit.score.method,
                    quality: hit.score.quality(),
                },
            ));
        }
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        hits.into_iter().take(limit).map(|(_, h)| h).collect()
    }
}

const MAX_SECTIONS: usize = 200;
const MAX_LINES: usize = 2_000;

pub(crate) fn section_label(line: &str) -> Option<(String, SectionKind)> {
    let trimmed = line
        .trim()
        .trim_start_matches('[')
        .trim_end_matches([']', ':'])
        .trim();
    let lower = trimmed.to_lowercase();
    let word = lower.split_whitespace().next()?;
    let kind = match word {
        "verse" | "stanza" => SectionKind::Verse,
        "chorus" | "refrain" => SectionKind::Chorus,
        "bridge" => SectionKind::Bridge,
        "pre-chorus" | "prechorus" | "tag" | "intro" | "outro" | "ending" | "interlude" => {
            SectionKind::Other
        }
        _ => return None,
    };
    let rest = lower[word.len()..].trim();
    if !rest.is_empty() && !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if trimmed.len() > 24 {
        return None;
    }
    let mut label = trimmed.to_owned();
    if let Some(first) = label.get(..1) {
        label = first.to_uppercase() + &label[1..];
    }
    Some((label, kind))
}

pub(crate) fn check_line(line: &str) -> AppResult<String> {
    let line = line.trim();
    if line.chars().count() > MAX_IMPORT_LINE_CHARS {
        return Err(AppError::Unsupported(
            "A lyric line is too long. Check that the file is plain song text",
        ));
    }
    Ok(line.to_owned())
}

/// Parse plain-text lyrics: stanzas separated by blank lines, optional
/// "Verse 1" / "[Chorus]" labels, optional title on the first line.
pub fn song_from_text(id: String, text: &str, title_hint: Option<String>) -> AppResult<Song> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut blocks: Vec<Vec<String>> = Vec::new();
    for block in normalized.split("\n\n") {
        let lines: Vec<String> = block
            .lines()
            .map(check_line)
            .collect::<AppResult<Vec<_>>>()?
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect();
        if !lines.is_empty() {
            blocks.push(lines);
        }
    }
    let mut title = title_hint.filter(|t| !t.trim().is_empty());
    if title.is_none()
        && blocks.len() > 1
        && blocks[0].len() == 1
        && section_label(&blocks[0][0]).is_none()
    {
        title = Some(blocks.remove(0).remove(0));
    }

    let mut sections: Vec<SongSection> = Vec::new();
    let mut order: Vec<String> = Vec::new();
    for mut lines in blocks {
        let labelled = section_label(&lines[0]);
        if let Some((label, _)) = &labelled {
            lines.remove(0);
            if lines.is_empty() {
                // A bare "[Chorus]" repeats an earlier section.
                if let Some(existing) = sections
                    .iter()
                    .find(|s| s.label.eq_ignore_ascii_case(label))
                {
                    order.push(existing.id.clone());
                }
                continue;
            }
        }
        let (label, kind) = labelled.unwrap_or_else(|| {
            let verses = sections
                .iter()
                .filter(|s| s.kind == SectionKind::Verse)
                .count();
            (format!("Verse {}", verses + 1), SectionKind::Verse)
        });
        let id = format!("s{}", sections.len() + 1);
        order.push(id.clone());
        sections.push(SongSection {
            id,
            label,
            kind,
            lines,
        });
    }
    validate_size(&sections)?;
    let explicit_order = order.len() != sections.len();
    Ok(Song {
        id,
        title: title.unwrap_or_else(|| "Untitled song".to_owned()),
        authors: Vec::new(),
        year: None,
        rights: "Imported by the user, who confirmed they may use and display it".to_owned(),
        source: ContentSource::Imported,
        sections,
        order: if explicit_order { order } else { Vec::new() },
        timed_lines: None,
        credit: None,
    })
}

/// Parse an LRC file into display sections (split at empty timed lines, at
/// most four lines each) and keep the timing for later synchronisation.
pub fn song_from_lrc(id: String, text: &str, title_hint: Option<String>) -> AppResult<Song> {
    let doc = parse_lrc(text);
    if doc.lines.iter().all(|l| l.text.trim().is_empty()) {
        return Err(AppError::Unsupported(
            "The LRC file has no timed lyric lines",
        ));
    }
    let mut sections: Vec<SongSection> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let flush = |current: &mut Vec<String>, sections: &mut Vec<SongSection>| {
        if !current.is_empty() {
            let n = sections.len() + 1;
            sections.push(SongSection {
                id: format!("s{n}"),
                label: format!("Part {n}"),
                kind: SectionKind::Other,
                lines: std::mem::take(current),
            });
        }
    };
    for line in &doc.lines {
        let text = check_line(&line.text)?;
        if text.is_empty() {
            flush(&mut current, &mut sections);
        } else {
            current.push(text);
            if current.len() == 4 {
                flush(&mut current, &mut sections);
            }
        }
    }
    flush(&mut current, &mut sections);
    validate_size(&sections)?;
    Ok(Song {
        id,
        title: title_hint
            .filter(|t| !t.trim().is_empty())
            .or(doc.title)
            .unwrap_or_else(|| "Untitled song".to_owned()),
        authors: doc.artist.into_iter().collect(),
        year: None,
        rights: "Imported by the user, who confirmed they may use and display it".to_owned(),
        source: ContentSource::Imported,
        sections,
        order: Vec::new(),
        timed_lines: Some(doc.lines),
        credit: None,
    })
}

pub(crate) fn validate_size(sections: &[SongSection]) -> AppResult<()> {
    if sections.is_empty() {
        return Err(AppError::Unsupported("No lyrics were found in the file"));
    }
    let lines: usize = sections.iter().map(|s| s.lines.len()).sum();
    if sections.len() > MAX_SECTIONS || lines > MAX_LINES {
        return Err(AppError::TooLarge(
            "The song is longer than Voxlumeo supports (2,000 lines)",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::assets::{ContentAssets, FsAssets};

    fn library() -> SongLibrary {
        let bytes = FsAssets::source_tree()
            .read("data/hymns/hymns.json")
            .unwrap();
        SongLibrary::new(parse_bundled(&bytes).unwrap())
    }

    #[test]
    fn sung_phrase_finds_the_hymn() {
        let hits = library().search("i once was lost but now am found", 5);
        assert_eq!(hits[0].song_id, "amazing-grace");
        assert_eq!(hits[0].matched_on, SongMatchField::Lyrics);
        assert_eq!(hits[0].section_label.as_deref(), Some("Verse 1"));
        assert_eq!(hits[0].method, MatchMethod::Exact);
    }

    #[test]
    fn misheard_lyrics_still_suggest_with_lower_quality() {
        let hits = library().search(
            "when peace like a river attended my way when sorrows like see billows",
            3,
        );
        assert_eq!(hits[0].song_id, "it-is-well");
        assert_ne!(hits[0].method, MatchMethod::Exact);
    }

    #[test]
    fn title_search_and_arrangement_repeat_the_refrain() {
        let lib = library();
        let hits = lib.search("blessed assurance", 3);
        assert_eq!(hits[0].matched_on, SongMatchField::Title);
        let song = lib.get("it-is-well").unwrap();
        let labels: Vec<&str> = song
            .arrangement()
            .iter()
            .map(|s| s.label.as_str())
            .collect();
        assert_eq!(labels[..4], ["Verse 1", "Refrain", "Verse 2", "Refrain"]);
    }

    #[test]
    fn text_import_reads_title_labels_and_repeats() {
        let song = song_from_text(
            "imp-1".into(),
            "Morning Light\n\nVerse 1\nWe wake to sing\nAnd greet the day\n\n[Chorus]\nLight, light\nMorning light\n\nSecond verse line one\nline two\n\n[Chorus]",
            None,
        )
        .unwrap();
        assert_eq!(song.title, "Morning Light");
        let labels: Vec<&str> = song
            .arrangement()
            .iter()
            .map(|s| s.label.as_str())
            .collect();
        assert_eq!(labels, ["Verse 1", "Chorus", "Verse 2", "Chorus"]);
    }

    #[test]
    fn lrc_import_groups_lines_and_keeps_timing() {
        let song = song_from_lrc(
            "imp-2".into(),
            "[ti:Sample]\n[00:01.00]a\n[00:02.00]b\n[00:03.00]\n[00:04.00]c",
            None,
        )
        .unwrap();
        assert_eq!(song.title, "Sample");
        assert_eq!(song.sections.len(), 2);
        assert_eq!(song.timed_lines.as_ref().unwrap().len(), 4);
        assert!(song_from_lrc("x".into(), "no timing here", None).is_err());
    }

    #[test]
    fn rejects_empty_and_oversized_lyrics() {
        assert!(song_from_text("x".into(), "   \n\n  ", None).is_err());
        let long = "word ".repeat(200);
        assert!(song_from_text("x".into(), &long, None).is_err());
    }
}
