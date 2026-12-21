//! CCLI SongSelect lyrics downloads, for churches with a CCLI licence.
//!
//! Two layouts are read, written from the published format descriptions
//! (cross-checked against OpenLP's importer, without copying its code):
//!
//! - **`.usr`** ("SongSelect Import File"): INI-like. `[S A<song number>]`,
//!   `Title=`, `Author=` (`|` or `/` separated, often "Last, First"),
//!   `Copyright=`, `Fields=` and `Words=` (sections separated by the literal
//!   `/t`, lines within `Words` by `/n`).
//! - **Lyrics `.txt`:** title, then blank-line-separated sections each headed
//!   "Verse 1", "Chorus" …, then a footer with "CCLI Song # …", writers,
//!   "© …", the terms line and "CCLI License # …". In the older layout the
//!   CCLI line comes first; in the 2023 layout the writers come first.
//!
//! The song's credit line (writers, copyright, CCLI numbers) is kept so it
//! can be shown with the lyrics, as CCLI's licence asks.

use super::ContentSource;
use super::songs::{SectionKind, Song, SongSection, check_line, section_label, validate_size};
use crate::errors::{AppError, AppResult};

pub const RIGHTS: &str =
    "From CCLI SongSelect. Show it under your church's CCLI licence, with the credit line";

/// Decode an imported text file: UTF-8 (with or without BOM), UTF-16 with a
/// BOM or obvious zero bytes, otherwise Windows-1252 (older SongSelect files).
pub fn decode_text(bytes: &[u8]) -> AppResult<String> {
    let utf16 = |data: &[u8], le: bool| -> AppResult<String> {
        let units: Vec<u16> = data
            .chunks(2)
            .filter(|c| c.len() == 2)
            .map(|c| {
                if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16(&units)
            .map_err(|_| AppError::Unsupported("The file's text could not be read"))
    };
    let text = match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec())
            .map_err(|_| AppError::Unsupported("The file's text could not be read"))?,
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true)?,
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false)?,
        _ => {
            // Zero bytes mean UTF-16 without a BOM (also valid UTF-8, so
            // test for it first).
            let sample = &bytes[..bytes.len().min(400)];
            let zeros_odd = sample
                .iter()
                .skip(1)
                .step_by(2)
                .filter(|b| **b == 0)
                .count();
            let zeros_even = sample.iter().step_by(2).filter(|b| **b == 0).count();
            let half = sample.len() / 4;
            if zeros_odd > half && zeros_even == 0 {
                utf16(bytes, true)?
            } else if zeros_even > half && zeros_odd == 0 {
                utf16(bytes, false)?
            } else {
                match std::str::from_utf8(bytes) {
                    Ok(text) => text.to_owned(),
                    Err(_) => bytes.iter().map(|b| windows_1252(*b)).collect(),
                }
            }
        }
    };
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r' | '\u{80}'..='\u{9f}'))
    {
        return Err(AppError::Unsupported("That does not look like a text file"));
    }
    Ok(text.trim_start_matches('\u{feff}').to_owned())
}

fn windows_1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

#[derive(Debug, Default, PartialEq)]
struct Parsed {
    title: Option<String>,
    authors: Vec<String>,
    copyright: Option<String>,
    song_number: Option<String>,
    licence_number: Option<String>,
    /// (heading, lines) in performance order.
    sections: Vec<(Option<String>, Vec<String>)>,
}

fn digits(text: &str) -> Option<String> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let number: String = text[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    Some(number)
}

fn split_authors(value: &str, reverse_commas: bool) -> Vec<String> {
    let parts: Vec<&str> = if value.contains('|') {
        value.split('|').collect()
    } else {
        value.split('/').collect()
    };
    parts
        .into_iter()
        .map(|a| {
            let a = a.trim();
            match a.split_once(',') {
                Some((last, first)) if reverse_commas && !first.trim().is_empty() => {
                    format!("{} {}", first.trim(), last.trim())
                }
                _ => a.to_owned(),
            }
        })
        .filter(|a| !a.is_empty())
        .map(|a| a.chars().take(120).collect())
        .take(12)
        .collect()
}

fn clean_copyright(value: &str) -> Option<String> {
    let value = value
        .trim()
        .trim_start_matches('©')
        .trim_start_matches("(C)")
        .trim_start_matches("(c)")
        .trim()
        .replace(" | ", "; ")
        .replace('|', "; ");
    (!value.is_empty()).then(|| format!("© {}", value.chars().take(300).collect::<String>()))
}

/// A `.usr` file. Errors when it has no lyrics.
fn parse_usr(text: &str) -> AppResult<Parsed> {
    let mut parsed = Parsed::default();
    let (mut fields, mut words) = (None::<String>, None::<String>);
    for raw in text.lines() {
        let mut line = raw.trim();
        if let Some(rest) = line.strip_prefix("[S ")
            && let Some((id, after)) = rest.split_once(']')
        {
            parsed.song_number = digits(id);
            line = after.trim();
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Title" => parsed.title = Some(value.to_owned()).filter(|v| !v.is_empty()),
            "Author" => parsed.authors = split_authors(value, true),
            "Copyright" => parsed.copyright = clean_copyright(value),
            "Fields" => fields = Some(value.to_owned()),
            "Words" => words = Some(value.to_owned()),
            _ => {}
        }
    }
    let words = words.ok_or(AppError::Unsupported(
        "The SongSelect file has no lyrics (no Words= line)",
    ))?;
    let fields = fields.unwrap_or_default();
    let names: Vec<&str> = fields.split("/t").collect();
    for (i, block) in words.split("/t").enumerate() {
        let lines: Vec<String> = block
            .replace(" | ", "/n")
            .split("/n")
            .map(|l| l.trim().to_owned())
            .collect();
        let heading = names
            .get(i)
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty());
        parsed.sections.push((heading, lines));
    }
    Ok(parsed)
}

fn is_terms_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("for use solely with")
        || lower.contains("www.ccli.com")
        || lower.starts_with("all rights reserved")
}

fn is_licence_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.starts_with("ccli") && (lower.contains("licen") || lower.contains("lizenz"))
}

/// A SongSelect lyrics `.txt`, or `None` when the text has no CCLI footer
/// (then it is ordinary pasted or plain-text lyrics).
fn parse_txt(text: &str) -> Option<Parsed> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let marked = lines.iter().any(|l| {
        let lower = l.to_lowercase();
        lower.contains("ccli.com") || lower.contains("songselect") || lower.starts_with("ccli song")
    });
    let first = lines.iter().position(|l| !l.is_empty())?;
    let ccli = lines
        .iter()
        .skip(first + 1)
        .position(|l| l.starts_with("CCLI"))?
        + first
        + 1;
    if !marked {
        return None;
    }
    let mut parsed = Parsed {
        title: Some(lines[first].to_owned()),
        ..Parsed::default()
    };
    // 2023 layout: writers sit directly above the CCLI line.
    let mut lyrics_end = ccli;
    if ccli > first + 1 && !lines[ccli - 1].is_empty() && !lines[ccli - 1].starts_with('©') {
        // Only when that line is not itself the end of a stanza: a stanza
        // is preceded by its heading; the writers line follows a blank line.
        if ccli >= 2 && lines[ccli - 2].is_empty() {
            parsed.authors = split_authors(lines[ccli - 1], false);
            lyrics_end = ccli - 1;
        }
    }
    for line in &lines[ccli..] {
        if line.is_empty() || is_terms_line(line) {
            continue;
        }
        if is_licence_line(line) {
            parsed.licence_number = digits(line);
        } else if line.starts_with("CCLI") {
            parsed.song_number = parsed.song_number.take().or_else(|| digits(line));
        } else if line.starts_with('©')
            || line.starts_with("(C)")
            || line.to_lowercase().starts_with("copyright")
        {
            let line = line.strip_prefix("Copyright").unwrap_or(line);
            parsed.copyright = clean_copyright(line);
        } else if parsed.authors.is_empty() {
            parsed.authors = split_authors(line, false);
        }
    }
    let body = lines[first + 1..lyrics_end].join("\n");
    for block in body.split("\n\n") {
        let mut block_lines: Vec<String> = block
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| !l.is_empty())
            .collect();
        if block_lines.is_empty() {
            continue;
        }
        let heading = if block_lines.len() > 1 || looks_like_heading(&block_lines[0]) {
            looks_like_heading(&block_lines[0]).then(|| block_lines.remove(0))
        } else {
            None
        };
        parsed.sections.push((heading, block_lines));
    }
    Some(parsed)
}

/// SongSelect headings: the usual section names plus its own (Misc, Vamp …).
fn looks_like_heading(line: &str) -> bool {
    if section_label(line).is_some() {
        return true;
    }
    let lower = line.trim().to_lowercase();
    let word = lower.split_whitespace().next().unwrap_or("");
    let rest = lower[word.len()..].trim();
    matches!(
        word,
        "misc"
            | "vamp"
            | "instrumental"
            | "turnaround"
            | "coda"
            | "channel"
            | "chant"
            | "vers"
            | "refrain"
    ) && (rest.is_empty() || rest.chars().all(|c| c.is_ascii_digit()))
}

fn kind_of(heading: &str) -> SectionKind {
    if let Some((_, kind)) = section_label(heading) {
        return kind;
    }
    let lower = heading.to_lowercase();
    if lower.starts_with("ver") {
        SectionKind::Verse
    } else if lower.starts_with("ch") || lower.starts_with("ref") {
        SectionKind::Chorus
    } else if lower.starts_with("br") {
        SectionKind::Bridge
    } else {
        SectionKind::Other
    }
}

fn into_song(parsed: Parsed, id: String, title_hint: Option<String>) -> AppResult<Song> {
    let mut sections: Vec<SongSection> = Vec::new();
    let mut order: Vec<String> = Vec::new();
    for (heading, raw_lines) in parsed.sections {
        let mut lines = raw_lines
            .iter()
            .map(|l| check_line(l))
            .collect::<AppResult<Vec<_>>>()?
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>();
        let mut heading = heading;
        // "(PRE-CHORUS)" / "(BRIDGE)" first lines name an unnamed section.
        if lines.len() > 1 && lines[0].starts_with('(') && lines[0].ends_with(')') {
            let named = lines.remove(0);
            heading = Some(
                named
                    .trim_matches(|c| c == '(' || c == ')')
                    .trim()
                    .to_owned(),
            );
        }
        if lines.is_empty() {
            continue;
        }
        let label = heading
            .map(|h| {
                let h: String = h.chars().take(24).collect();
                let mut chars = h.chars();
                match chars.next() {
                    Some(first) => first
                        .to_uppercase()
                        .chain(chars.flat_map(char::to_lowercase))
                        .collect(),
                    None => h,
                }
            })
            .unwrap_or_else(|| {
                format!(
                    "Verse {}",
                    sections
                        .iter()
                        .filter(|s| s.kind == SectionKind::Verse)
                        .count()
                        + 1
                )
            });
        // A repeated chorus with the same words reuses its section.
        if let Some(existing) = sections
            .iter()
            .find(|s| s.label == label && s.lines == lines)
        {
            order.push(existing.id.clone());
            continue;
        }
        let id = format!("s{}", sections.len() + 1);
        order.push(id.clone());
        sections.push(SongSection {
            id,
            kind: kind_of(&label),
            label,
            lines,
        });
    }
    validate_size(&sections)?;
    let mut credit: Vec<String> = Vec::new();
    if !parsed.authors.is_empty() {
        credit.push(parsed.authors.join(", "));
    }
    credit.extend(parsed.copyright);
    credit.extend(parsed.song_number.map(|n| format!("CCLI Song # {n}")));
    credit.extend(parsed.licence_number.map(|n| format!("CCLI License # {n}")));
    let explicit_order = order.len() != sections.len();
    Ok(Song {
        id,
        title: title_hint
            .filter(|t| !t.trim().is_empty())
            .or(parsed.title)
            .map(|t| t.chars().take(200).collect())
            .unwrap_or_else(|| "Untitled song".to_owned()),
        authors: parsed.authors,
        year: None,
        rights: RIGHTS.to_owned(),
        source: ContentSource::Imported,
        sections,
        order: if explicit_order { order } else { Vec::new() },
        timed_lines: None,
        credit: (!credit.is_empty()).then(|| credit.join(" · ")),
    })
}

pub fn song_from_usr(id: String, text: &str, title_hint: Option<String>) -> AppResult<Song> {
    into_song(parse_usr(text)?, id, title_hint)
}

/// A SongSelect lyrics text, or `None` when it is ordinary lyrics text.
pub fn song_from_songselect_txt(
    id: String,
    text: &str,
    title_hint: Option<String>,
) -> Option<AppResult<Song>> {
    parse_txt(text).map(|parsed| into_song(parsed, id, title_hint))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Original test lyrics (not a real song) in SongSelect's layouts.
    const USR: &str = "[File]\r\nType=SongSelect Import File\r\nVersion=3.0\r\n[S A1234567]\r\nTitle=Morning Light\r\nAuthor=Example, Anna | Sample, Ben\r\nCopyright=2020 Example Music | Sample Songs\r\nAdmin=Example Admin\r\nKeys=G\r\nFields=Verse 1/tChorus 1/tVerse 2/tMisc 1\r\nWords=Morning light is rising/nOver every hill/tSing, sing, sing/nSing it still/tEvening comes and settles/nQuiet, calm and still/t(BRIDGE)/nHold on, hold on\r\n";

    const TXT_2023: &str = "Morning Light\n\nVerse 1\nMorning light is rising\nOver every hill\n\nChorus\nSing, sing, sing\nSing it still\n\nVerse 2\nEvening comes and settles\nQuiet, calm and still\n\nChorus\nSing, sing, sing\nSing it still\n\nAnna Example | Ben Sample\nCCLI Song # 1234567\n© 2020 Example Music | Sample Songs\nFor use solely with the SongSelect® Terms of Use.  All rights reserved. www.ccli.com\nCCLI License # 7654321\n";

    const TXT_OLD: &str = "Morning Light\n\nVerse 1\nMorning light is rising\nOver every hill\n\n\nChorus 1\nSing, sing, sing\nSing it still\n\n\nCCLI Song # 1234567\n© 2020 Example Music\nAnna Example | Ben Sample\nFor use solely with the SongSelect Terms of Use.  All rights Reserved.  www.ccli.com\nCCLI License # 7654321\n";

    #[test]
    fn reads_a_usr_file() {
        let song = song_from_usr("u".into(), USR, None).unwrap();
        assert_eq!(song.title, "Morning Light");
        assert_eq!(song.authors, ["Anna Example", "Ben Sample"]);
        let labels: Vec<_> = song
            .sections
            .iter()
            .map(|s| (s.label.as_str(), s.kind))
            .collect();
        assert_eq!(
            labels,
            [
                ("Verse 1", SectionKind::Verse),
                ("Chorus 1", SectionKind::Chorus),
                ("Verse 2", SectionKind::Verse),
                ("Bridge", SectionKind::Bridge)
            ]
        );
        assert_eq!(song.sections[3].lines, ["Hold on, hold on"]);
        assert_eq!(
            song.credit.as_deref(),
            Some(
                "Anna Example, Ben Sample · © 2020 Example Music; Sample Songs · CCLI Song # 1234567"
            )
        );
    }

    #[test]
    fn reads_the_2023_text_layout_and_reuses_the_repeated_chorus() {
        let song = song_from_songselect_txt("t".into(), TXT_2023, None)
            .unwrap()
            .unwrap();
        assert_eq!(song.title, "Morning Light");
        assert_eq!(song.authors, ["Anna Example", "Ben Sample"]);
        assert_eq!(song.sections.len(), 3);
        assert_eq!(song.order, ["s1", "s2", "s3", "s2"]);
        assert!(song.sections.iter().all(|s| {
            !s.lines
                .iter()
                .any(|l| l.contains("CCLI") || l.contains("Sample"))
        }));
        assert_eq!(
            song.credit.as_deref(),
            Some(
                "Anna Example, Ben Sample · © 2020 Example Music; Sample Songs · CCLI Song # 1234567 · CCLI License # 7654321"
            )
        );
    }

    #[test]
    fn reads_the_older_text_layout() {
        let song = song_from_songselect_txt("t".into(), TXT_OLD, Some("My title".into()))
            .unwrap()
            .unwrap();
        assert_eq!(song.title, "My title");
        assert_eq!(song.authors, ["Anna Example", "Ben Sample"]);
        assert_eq!(song.sections.len(), 2);
        assert_eq!(
            song.sections[1].lines,
            ["Sing, sing, sing", "Sing it still"]
        );
        assert!(
            song.credit
                .unwrap()
                .ends_with("CCLI Song # 1234567 · CCLI License # 7654321")
        );
    }

    #[test]
    fn ordinary_lyrics_are_not_mistaken_for_songselect() {
        assert!(
            song_from_songselect_txt("t".into(), "Title\n\nVerse 1\nLine one\nLine two\n", None)
                .is_none()
        );
        // A lyric that merely starts with "CCLI" is not enough on its own.
        assert!(
            song_from_songselect_txt("t".into(), "Title\n\nCCLI is in my song\n", None).is_none()
        );
    }

    #[test]
    fn decodes_bom_utf16_and_windows_1252() {
        assert_eq!(decode_text(b"\xEF\xBB\xBFGrace").unwrap(), "Grace");
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("Grâce".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(decode_text(&utf16).unwrap(), "Grâce");
        let no_bom: Vec<u8> = "Title=Hi"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(decode_text(&no_bom).unwrap(), "Title=Hi");
        assert_eq!(decode_text(b"\x93Amen\x94 \xA9").unwrap(), "“Amen” ©");
        assert!(decode_text(b"\x00\x01\x02\x03\x00\x05\x00").is_err());
    }

    #[test]
    fn a_usr_without_words_is_rejected() {
        assert!(song_from_usr("u".into(), "[S A1]\nTitle=X\n", None).is_err());
    }
}
