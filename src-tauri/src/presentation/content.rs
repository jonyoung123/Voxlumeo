//! Resolving operator-approved content references into presentable blocks.
//!
//! The webview never sends text to show: it sends a validated reference
//! (edition + verses, song id, book passage) and the native side resolves it
//! from the local corpus. Nothing unindexed or invented can reach an output.
//! Long verses and paragraphs are split into operator-controlled blocks
//! rather than shrunk (AGENTS.md §10.1).

use serde::{Deserialize, Serialize};

use crate::content::ContentState;
use crate::content::bible::{MAX_PASSAGE_VERSES, format_label};
use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ContentRef {
    Scripture {
        edition: String,
        book: String,
        chapter: u16,
        verse_start: u16,
        verse_end: u16,
    },
    Song {
        song_id: String,
        #[serde(default)]
        lines_per_block: Option<u8>,
    },
    Book {
        book_id: String,
        chapter: u32,
        paragraph_start: u32,
        paragraph_end: u32,
    },
    /// Local content with the operator's own wording, typed in the preview
    /// (a typo fixed, a line shortened). The text is resolved from `base`
    /// first, then each block's lines are replaced; the block count must
    /// match. Only the operator window can send one, and it still needs Take
    /// live, so nothing reaches an output without that operator's approval.
    Edited {
        base: Box<ContentRef>,
        blocks: Vec<Vec<String>>,
    },
}

impl ContentRef {
    /// The underlying reference (itself unless edited).
    pub fn base(&self) -> &ContentRef {
        match self {
            ContentRef::Edited { base, .. } => base,
            other => other,
        }
    }
}

pub const MAX_EDITED_LINES_PER_BLOCK: usize = 8;
pub const MAX_EDITED_LINE_CHARS: usize = 400;
pub const EDITED_NOTICE: &str = "Wording edited by the operator.";

/// Replace a resolved item's wording with the operator's edits.
pub fn apply_edits(
    mut resolved: PresentableContent,
    edited_ref: &ContentRef,
) -> AppResult<PresentableContent> {
    let ContentRef::Edited { base, blocks } = edited_ref else {
        return Ok(resolved);
    };
    if matches!(**base, ContentRef::Edited { .. }) {
        return Err(AppError::InvalidInput("edited content"));
    }
    if blocks.len() != resolved.blocks.len() {
        return Err(AppError::InvalidInput(
            "the edited text no longer matches its passage; preview it again",
        ));
    }
    for (block, lines) in resolved.blocks.iter_mut().zip(blocks) {
        let clean: Vec<String> = lines
            .iter()
            .map(|l| {
                l.chars()
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect::<String>()
                    .trim()
                    .to_owned()
            })
            .filter(|l| !l.is_empty())
            .collect();
        if clean.is_empty() {
            return Err(AppError::InvalidInput("an edited block is empty"));
        }
        if clean.len() > MAX_EDITED_LINES_PER_BLOCK
            || clean
                .iter()
                .any(|l| l.chars().count() > MAX_EDITED_LINE_CHARS)
        {
            return Err(AppError::InvalidInput(
                "an edited block is too long (8 lines of 400 characters at most)",
            ));
        }
        block.lines = clean;
    }
    resolved.content_ref = edited_ref.clone();
    resolved.notice = Some(match resolved.notice.take() {
        Some(existing) => format!("{EDITED_NOTICE} {existing}"),
        None => EDITED_NOTICE.to_owned(),
    });
    Ok(resolved)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ContentKind {
    Scripture,
    Song,
    Book,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentBlock {
    /// Operator-facing position, e.g. "John 3:16" or "Verse 2".
    pub label: String,
    pub lines: Vec<String>,
    /// Audience-facing attribution for this block, e.g. "John 3:16 · WEB".
    pub meta: String,
    /// Song blocks from a timed (LRC) source: when the block's first line
    /// starts in the recording. Absent when timing is unknown; Voxlumeo
    /// never invents it. Operator-only (never part of the render payload).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentableContent {
    pub content_ref: ContentRef,
    pub kind: ContentKind,
    pub title: String,
    pub subtitle: String,
    pub blocks: Vec<ContentBlock>,
    /// Operator-facing rights line for licensed text (online Bible
    /// versions), e.g. the publisher's copyright. Never sent to outputs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
}

pub const MAX_BLOCKS: usize = 200;

/// Start time of every displayed line, in display order, for a song whose
/// lines came one-to-one from a timed LRC file (no reordering). `None` when
/// the timing cannot be trusted to line up.
fn line_timings(song: &crate::content::songs::Song) -> Option<Vec<u64>> {
    let timed = song.timed_lines.as_ref()?;
    if !song.order.is_empty() {
        return None;
    }
    let times: Vec<u64> = timed
        .iter()
        .filter(|l| !l.text.trim().is_empty())
        .map(|l| l.time_ms)
        .collect();
    let displayed: usize = song.sections.iter().map(|s| s.lines.len()).sum();
    (times.len() == displayed && times.windows(2).all(|w| w[0] <= w[1])).then_some(times)
}
const SCRIPTURE_BLOCK_CHARS: usize = 240;
const BOOK_BLOCK_CHARS: usize = 320;
const MAX_BOOK_PARAGRAPHS: u32 = 10;

/// Split text into chunks of at most `max` characters at sentence or clause
/// boundaries; a single over-long sentence is split at word boundaries.
pub fn split_text(text: &str, max: usize) -> Vec<String> {
    let text = text.trim();
    if text.chars().count() <= max {
        return vec![text.to_owned()];
    }
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        current.push(c);
        if matches!(c, '.' | ';' | ':' | '?' | '!' | '”') && current.trim().chars().count() > 20 {
            pieces.push(std::mem::take(&mut current));
        }
    }
    if !current.trim().is_empty() {
        pieces.push(current);
    }
    let mut chunks: Vec<String> = Vec::new();
    for piece in pieces {
        let piece = piece.trim();
        let fits = chunks
            .last()
            .is_some_and(|last: &String| last.chars().count() + 1 + piece.chars().count() <= max);
        if fits {
            let last = chunks.last_mut().expect("checked");
            last.push(' ');
            last.push_str(piece);
        } else if piece.chars().count() <= max {
            chunks.push(piece.to_owned());
        } else {
            let mut chunk = String::new();
            for word in piece.split_whitespace() {
                if !chunk.is_empty() && chunk.chars().count() + 1 + word.chars().count() > max {
                    chunks.push(std::mem::take(&mut chunk));
                }
                if !chunk.is_empty() {
                    chunk.push(' ');
                }
                chunk.push_str(word);
            }
            if !chunk.is_empty() {
                chunks.push(chunk);
            }
        }
    }
    chunks
}

fn numbered(label: &str, index: usize, total: usize) -> String {
    if total > 1 {
        format!("{label} ({}/{total})", index + 1)
    } else {
        label.to_owned()
    }
}

fn valid_slug(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Shape-check a Scripture reference; returns its verse range.
pub fn validate_scripture(reference: &ContentRef) -> AppResult<(u16, u16)> {
    let ContentRef::Scripture {
        edition,
        verse_start,
        verse_end,
        chapter,
        ..
    } = reference
    else {
        return Err(AppError::InvalidInput("Scripture reference"));
    };
    if !valid_slug(edition) || *chapter == 0 || *verse_start == 0 || verse_end < verse_start {
        return Err(AppError::InvalidInput("Scripture reference"));
    }
    if verse_end - verse_start >= MAX_PASSAGE_VERSES {
        return Err(AppError::InvalidInput("passages are limited to 40 verses"));
    }
    Ok((*verse_start, *verse_end))
}

/// Blocks for verses already loaded from a local edition or fetched from an
/// online version. Each verse is split into readable blocks, never shrunk.
pub fn scripture_content(
    reference: &ContentRef,
    book_name: &str,
    verses: &[(u16, &str)],
    abbreviation: &str,
    subtitle: String,
    notice: Option<String>,
) -> AppResult<PresentableContent> {
    let ContentRef::Scripture { chapter, .. } = reference else {
        return Err(AppError::InvalidInput("Scripture reference"));
    };
    let Some(first) = verses.first().map(|v| v.0) else {
        return Err(AppError::NotFound("passage"));
    };
    let mut blocks = Vec::new();
    for (verse, text) in verses {
        let label = format_label(book_name, *chapter, Some(*verse), None);
        let chunks = split_text(text, SCRIPTURE_BLOCK_CHARS);
        let total = chunks.len();
        for (i, chunk) in chunks.into_iter().enumerate() {
            blocks.push(ContentBlock {
                label: numbered(&label, i, total),
                lines: vec![chunk],
                meta: format!("{label} · {abbreviation}"),
                start_ms: None,
            });
        }
    }
    let last = verses.last().map(|v| v.0).unwrap_or(first);
    Ok(PresentableContent {
        content_ref: reference.clone(),
        kind: ContentKind::Scripture,
        title: format_label(
            book_name,
            *chapter,
            Some(first),
            (last > first).then_some(last),
        ),
        subtitle,
        blocks,
        notice,
    })
}

pub fn resolve(content: &ContentState, reference: &ContentRef) -> AppResult<PresentableContent> {
    let resolved = match reference {
        ContentRef::Edited { base, .. } => {
            return apply_edits(resolve(content, base.base())?, reference);
        }
        ContentRef::Scripture {
            edition,
            book,
            chapter,
            ..
        } => {
            let (verse_start, verse_end) = validate_scripture(reference)?;
            let catalog = content.catalog()?;
            let book_index = catalog
                .book_index(book)
                .ok_or(AppError::NotFound("book of the Bible"))?;
            let bible = content.edition(edition)?;
            let verses = bible.verses(book_index, *chapter, verse_start, verse_end);
            scripture_content(
                reference,
                &catalog.books[book_index].name,
                &verses,
                &bible.info.abbreviation,
                bible.info.name.clone(),
                None,
            )?
        }
        ContentRef::Song {
            song_id,
            lines_per_block,
        } => {
            if !valid_slug(song_id) {
                return Err(AppError::InvalidInput("song"));
            }
            let per_block = usize::from(lines_per_block.unwrap_or(2).clamp(1, 4));
            let library = content.songs()?;
            let song = library.get(song_id).ok_or(AppError::NotFound("song"))?;
            let timings = line_timings(song);
            let mut line_cursor = 0usize;
            let mut blocks = Vec::new();
            for section in song.arrangement() {
                let chunks: Vec<&[String]> = section.lines.chunks(per_block).collect();
                let total = chunks.len();
                for (i, lines) in chunks.into_iter().enumerate() {
                    let start_ms = timings.as_ref().and_then(|t| t.get(line_cursor).copied());
                    line_cursor += lines.len();
                    // A licensed song's credit (writers, ©, CCLI numbers)
                    // shows on its first block, as CCLI asks.
                    let meta = match (&song.credit, blocks.is_empty()) {
                        (Some(credit), true) => format!("{} · {credit}", song.title),
                        _ => song.title.clone(),
                    };
                    blocks.push(ContentBlock {
                        label: numbered(&section.label, i, total),
                        lines: lines.to_vec(),
                        meta,
                        start_ms,
                    });
                }
            }
            PresentableContent {
                content_ref: reference.clone(),
                kind: ContentKind::Song,
                title: song.title.clone(),
                subtitle: song.authors.join(", "),
                blocks,
                notice: song.credit.clone(),
            }
        }
        ContentRef::Book {
            book_id,
            chapter,
            paragraph_start,
            paragraph_end,
        } => {
            if !valid_slug(book_id) || paragraph_end < paragraph_start {
                return Err(AppError::InvalidInput("book passage"));
            }
            if paragraph_end - paragraph_start >= MAX_BOOK_PARAGRAPHS {
                return Err(AppError::InvalidInput(
                    "book passages are limited to 10 paragraphs",
                ));
            }
            let library = content.books()?;
            let book = library.get(book_id).ok_or(AppError::NotFound("book"))?;
            let ch = book
                .chapters
                .get(*chapter as usize)
                .ok_or(AppError::NotFound("chapter"))?;
            let paragraphs = ch
                .paragraphs
                .get(
                    *paragraph_start as usize
                        ..=(*paragraph_end as usize).min(ch.paragraphs.len().saturating_sub(1)),
                )
                .filter(|p| !p.is_empty())
                .ok_or(AppError::NotFound("passage"))?;
            let meta = format!("{} — {}", book.meta.title, book.meta.author);
            let mut blocks = Vec::new();
            for (offset, paragraph) in paragraphs.iter().enumerate() {
                let label = format!("¶ {}", *paragraph_start as usize + offset + 1);
                let chunks = split_text(paragraph, BOOK_BLOCK_CHARS);
                let total = chunks.len();
                for (i, chunk) in chunks.into_iter().enumerate() {
                    blocks.push(ContentBlock {
                        label: numbered(&label, i, total),
                        lines: vec![chunk],
                        meta: meta.clone(),
                        start_ms: None,
                    });
                }
            }
            PresentableContent {
                content_ref: reference.clone(),
                kind: ContentKind::Book,
                title: book.meta.title.clone(),
                subtitle: format!("{} · {}", book.meta.author, ch.title),
                blocks,
                notice: None,
            }
        }
    };
    if resolved.blocks.is_empty() {
        return Err(AppError::NotFound("text to present"));
    }
    if resolved.blocks.len() > MAX_BLOCKS {
        return Err(AppError::TooLarge(
            "That passage is too long to present at once",
        ));
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::assets::FsAssets;
    use std::sync::Arc;

    fn content() -> ContentState {
        ContentState::new(Arc::new(FsAssets::source_tree()), None)
    }

    #[test]
    fn scripture_resolves_one_block_per_verse_with_attribution() {
        let c = content();
        let p = resolve(
            &c,
            &ContentRef::Scripture {
                edition: "web".into(),
                book: "JHN".into(),
                chapter: 3,
                verse_start: 16,
                verse_end: 17,
            },
        )
        .unwrap();
        assert_eq!(p.title, "John 3:16–17");
        assert_eq!(p.blocks.len(), 2);
        assert_eq!(p.blocks[0].meta, "John 3:16 · WEB");
        assert!(p.blocks[0].lines[0].starts_with("For God so loved"));
    }

    #[test]
    fn timed_songs_carry_block_start_times_and_untimed_songs_do_not() {
        let dir = tempfile::tempdir().unwrap();
        let c = ContentState::new(
            Arc::new(FsAssets::source_tree()),
            Some(crate::content::store::LibraryStore::new(dir.path())),
        );
        let lrc = "[ti:Test]\n[00:01.00]one\n[00:03.50]two\n[00:06.00]three\n[00:08.00]\n[00:09.00]four\n";
        let song = c
            .import_song(crate::content::Upload {
                file_name: "t.lrc".into(),
                bytes: lrc.as_bytes().to_vec(),
                title: None,
                author: None,
                rights_confirmed: true,
            })
            .unwrap();
        let p = resolve(
            &c,
            &ContentRef::Song {
                song_id: song.id.clone(),
                lines_per_block: Some(2),
            },
        )
        .unwrap();
        let starts: Vec<Option<u64>> = p.blocks.iter().map(|b| b.start_ms).collect();
        assert_eq!(starts, vec![Some(1_000), Some(6_000), Some(9_000)]);
        // A bundled hymn has no timing at all.
        let hymn = resolve(
            &c,
            &ContentRef::Song {
                song_id: "amazing-grace".into(),
                lines_per_block: None,
            },
        )
        .unwrap();
        assert!(hymn.blocks.iter().all(|b| b.start_ms.is_none()));
    }

    #[test]
    fn songselect_imports_show_their_credit_on_the_first_block_only() {
        let dir = tempfile::tempdir().unwrap();
        let c = ContentState::new(
            Arc::new(FsAssets::source_tree()),
            Some(crate::content::store::LibraryStore::new(dir.path())),
        );
        let usr = "[S A1234567]\nTitle=Morning Light\nAuthor=Example, Anna\nCopyright=2020 Example Music\nFields=Verse 1/tChorus 1\nWords=Morning light/nOver hills/tSing it/nSing it still\n";
        let song = c
            .import_song(crate::content::Upload {
                file_name: "morning.usr".into(),
                bytes: usr.as_bytes().to_vec(),
                title: None,
                author: None,
                rights_confirmed: true,
            })
            .unwrap();
        let p = resolve(
            &c,
            &ContentRef::Song {
                song_id: song.id.clone(),
                lines_per_block: Some(2),
            },
        )
        .unwrap();
        assert_eq!(
            p.blocks[0].meta,
            "Morning Light · Anna Example · © 2020 Example Music · CCLI Song # 1234567"
        );
        assert_eq!(p.blocks[1].meta, "Morning Light");
        assert!(p.notice.unwrap().contains("CCLI Song # 1234567"));
        // Pasted plain lyrics keep the plain title meta and no notice.
        let pasted = c
            .import_song(crate::content::Upload {
                file_name: "pasted-lyrics.txt".into(),
                bytes: b"Verse 1\nA line\nAnother line".to_vec(),
                title: Some("Pasted".into()),
                author: None,
                rights_confirmed: true,
            })
            .unwrap();
        let p = resolve(
            &c,
            &ContentRef::Song {
                song_id: pasted.id,
                lines_per_block: None,
            },
        )
        .unwrap();
        assert_eq!(p.blocks[0].meta, "Pasted");
        assert!(p.notice.is_none());
    }

    fn john(verse_start: u16, verse_end: u16) -> ContentRef {
        ContentRef::Scripture {
            edition: "web".into(),
            book: "JHN".into(),
            chapter: 3,
            verse_start,
            verse_end,
        }
    }

    #[test]
    fn next_and_previous_continue_through_the_chapter_and_stop_at_its_ends() {
        use crate::presentation::program::{Navigation, ProgramState};
        let c = content();
        let mut p = ProgramState::new("e".into());
        p.take(resolve(&c, &john(16, 16)).unwrap(), 0, 0).unwrap();
        p.set_locked(true);
        let mut rev = p.revision();
        // Inside the passage there is nothing to continue to.
        let (from, next) = p.continuation(Navigation::Next).expect("next verse");
        assert_eq!(next, john(17, 17));
        p.continue_to(resolve(&c, &next).unwrap(), &from, false, rev)
            .expect("continuing is allowed while locked");
        assert!(p.snapshot().content.unwrap().title.contains("3:17"));
        rev = p.revision();
        // A stale view of the live item is rejected.
        let (from, prev) = p.continuation(Navigation::Previous).unwrap();
        assert_eq!(prev, john(16, 16));
        assert!(
            p.continue_to(resolve(&c, &prev).unwrap(), &john(1, 1), true, rev)
                .is_err()
        );
        p.continue_to(resolve(&c, &prev).unwrap(), &from, true, rev)
            .unwrap();
        // Verse 36 is the last in John 3 (WEB): the next one does not resolve.
        let mut p = ProgramState::new("e".into());
        p.take(resolve(&c, &john(36, 36)).unwrap(), 0, 0).unwrap();
        let (_, beyond) = p.continuation(Navigation::Next).unwrap();
        assert!(matches!(resolve(&c, &beyond), Err(AppError::NotFound(_))));
        // Before verse 1 there is nothing.
        let mut p = ProgramState::new("e".into());
        p.take(resolve(&c, &john(1, 1)).unwrap(), 0, 0).unwrap();
        assert!(p.continuation(Navigation::Previous).is_none());
    }

    #[test]
    fn edited_wording_replaces_lines_but_keeps_the_reference() {
        let c = content();
        let base = resolve(&c, &john(16, 16)).unwrap();
        let blocks: Vec<Vec<String>> = base
            .blocks
            .iter()
            .enumerate()
            .map(|(i, _)| vec![format!("Edited block {i}\u{7}"), "  ".into()])
            .collect();
        let edited = ContentRef::Edited {
            base: Box::new(john(16, 16)),
            blocks: blocks.clone(),
        };
        let r = resolve(&c, &edited).unwrap();
        assert_eq!(
            r.blocks[0].lines,
            ["Edited block 0"],
            "control chars and blank lines removed"
        );
        assert_eq!(
            r.blocks[0].meta, base.blocks[0].meta,
            "the reference line is unchanged"
        );
        assert_eq!(r.content_ref, edited);
        assert_eq!(r.notice.as_deref(), Some(EDITED_NOTICE));
        // Wrong block count, empty blocks, nesting and oversize are refused.
        let wrong = ContentRef::Edited {
            base: Box::new(john(16, 17)),
            blocks: blocks.clone(),
        };
        assert!(resolve(&c, &wrong).is_err());
        let empty = ContentRef::Edited {
            base: Box::new(john(16, 16)),
            blocks: vec![vec![" ".into()]; blocks.len()],
        };
        assert!(resolve(&c, &empty).is_err());
        let nested = ContentRef::Edited {
            base: Box::new(edited.clone()),
            blocks: blocks.clone(),
        };
        assert!(resolve(&c, &nested).is_err());
        let long = ContentRef::Edited {
            base: Box::new(john(16, 16)),
            blocks: vec![vec!["x".repeat(401)]; blocks.len()],
        };
        assert!(resolve(&c, &long).is_err());
        // Continuing from an edited verse moves on to the next real verse.
        use crate::presentation::program::{Navigation, ProgramState};
        let mut p = ProgramState::new("e".into());
        p.take(r, 0, 0).unwrap();
        let blocks_len = p.snapshot().content.unwrap().blocks.len();
        p.navigate(
            Navigation::To {
                index: blocks_len - 1,
            },
            1,
        )
        .unwrap();
        let (_, next) = p.continuation(Navigation::Next).unwrap();
        assert_eq!(next, john(17, 17));
    }

    #[test]
    fn songs_follow_the_arrangement_in_small_blocks() {
        let c = content();
        let p = resolve(
            &c,
            &ContentRef::Song {
                song_id: "it-is-well".into(),
                lines_per_block: Some(2),
            },
        )
        .unwrap();
        assert_eq!(p.blocks[0].label, "Verse 1 (1/2)");
        assert_eq!(p.blocks[2].label, "Refrain");
        assert!(p.blocks.iter().all(|b| b.lines.len() <= 2));
    }

    #[test]
    fn long_paragraphs_split_into_blocks_not_shrunk() {
        let c = content();
        let p = resolve(
            &c,
            &ContentRef::Book {
                book_id: "orthodoxy".into(),
                chapter: 2,
                paragraph_start: 0,
                paragraph_end: 0,
            },
        )
        .unwrap();
        assert!(p.blocks.len() > 1);
        assert!(p.blocks.iter().all(|b| b.lines[0].chars().count() <= 320));
        assert_eq!(p.blocks[0].meta, "Orthodoxy — G. K. Chesterton");
    }

    #[test]
    fn rejects_invalid_or_missing_references() {
        let c = content();
        let bad = [
            ContentRef::Scripture {
                edition: "../x".into(),
                book: "JHN".into(),
                chapter: 3,
                verse_start: 1,
                verse_end: 1,
            },
            ContentRef::Scripture {
                edition: "web".into(),
                book: "JHN".into(),
                chapter: 3,
                verse_start: 1,
                verse_end: 60,
            },
            ContentRef::Scripture {
                edition: "web".into(),
                book: "XXX".into(),
                chapter: 1,
                verse_start: 1,
                verse_end: 1,
            },
            ContentRef::Song {
                song_id: "nope".into(),
                lines_per_block: None,
            },
            ContentRef::Book {
                book_id: "orthodoxy".into(),
                chapter: 999,
                paragraph_start: 0,
                paragraph_end: 0,
            },
        ];
        for r in bad {
            assert!(resolve(&c, &r).is_err(), "{r:?}");
        }
    }

    #[test]
    fn split_text_respects_limits_and_keeps_words() {
        let long = "word ".repeat(120);
        let chunks = split_text(&long, 100);
        assert!(chunks.iter().all(|c| c.chars().count() <= 100));
        assert_eq!(chunks.join(" ").split_whitespace().count(), 120);
    }
}
