//! LRC (timed lyrics) parsing.
//!
//! Supports several timestamps per line (`[00:12.00][01:30.50]Chorus line`),
//! `[offset:±ms]`, metadata tags (`ti`, `ar`, `al`, `length`) and two- or
//! three-digit fractions. Malformed lines are skipped and counted, never
//! guessed. Timing is only ever as good as the file: Voxlumeo does not
//! invent synchronisation (AGENTS.md §7).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimedLine {
    /// Milliseconds from the start of the recording, offset applied.
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LrcDocument {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub length_ms: Option<u64>,
    pub offset_ms: i64,
    pub lines: Vec<TimedLine>,
    pub malformed: usize,
}

fn parse_time(tag: &str) -> Option<u64> {
    let (min, rest) = tag.split_once(':')?;
    let minutes: u64 = min.trim().parse().ok()?;
    let (sec, frac) = match rest.split_once(['.', ':']) {
        Some((s, f)) => (s, Some(f)),
        None => (rest, None),
    };
    let seconds: u64 = sec.trim().parse().ok()?;
    if seconds >= 60 {
        return None;
    }
    let millis = match frac {
        None => 0,
        Some(f) if !f.is_empty() && f.len() <= 3 && f.chars().all(|c| c.is_ascii_digit()) => {
            let value: u64 = f.parse().ok()?;
            match f.len() {
                1 => value * 100,
                2 => value * 10,
                _ => value,
            }
        }
        Some(_) => return None,
    };
    Some(minutes * 60_000 + seconds * 1000 + millis)
}

pub fn parse_lrc(input: &str) -> LrcDocument {
    let mut doc = LrcDocument::default();
    let mut raw: Vec<(u64, String)> = Vec::new();
    for line in input.lines() {
        let mut rest = line.trim();
        if rest.is_empty() {
            continue;
        }
        let mut times = Vec::new();
        let mut is_tag = false;
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(close) = stripped.find(']') else {
                break;
            };
            let tag = &stripped[..close];
            if let Some(ms) = parse_time(tag) {
                times.push(ms);
            } else if let Some((key, value)) = tag.split_once(':') {
                let value = value.trim().to_owned();
                is_tag = true;
                match key.trim().to_ascii_lowercase().as_str() {
                    "ti" => doc.title = Some(value),
                    "ar" => doc.artist = Some(value),
                    "al" => doc.album = Some(value),
                    "offset" => doc.offset_ms = value.parse().unwrap_or(0),
                    "length" => doc.length_ms = parse_time(&value),
                    _ => {}
                }
            } else {
                break;
            }
            rest = stripped[close + 1..].trim_start();
        }
        if times.is_empty() {
            if !is_tag || !rest.is_empty() {
                doc.malformed += 1;
            }
            continue;
        }
        for t in times {
            raw.push((t, rest.trim().to_owned()));
        }
    }
    // A positive offset means lyrics should appear earlier.
    let offset = doc.offset_ms;
    doc.lines = raw
        .into_iter()
        .map(|(t, text)| TimedLine {
            time_ms: (t as i64 - offset).max(0) as u64,
            text,
        })
        .collect();
    doc.lines.sort_by_key(|l| l.time_ms);
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tags_multiple_timestamps_and_offset() {
        let doc = parse_lrc(
            "[ti:Morning Song]\n[ar:Test Choir]\n[offset:500]\n[00:10.00]First line\n[00:20.50][01:02.5]Repeated line\nnot a lyric line\n[00:30.123]Third\n[xx:yy]broken",
        );
        assert_eq!(doc.title.as_deref(), Some("Morning Song"));
        assert_eq!(doc.artist.as_deref(), Some("Test Choir"));
        let times: Vec<u64> = doc.lines.iter().map(|l| l.time_ms).collect();
        assert_eq!(times, vec![9_500, 20_000, 29_623, 62_000]);
        assert_eq!(doc.lines[1].text, "Repeated line");
        assert_eq!(doc.malformed, 2);
    }

    #[test]
    fn empty_timed_lines_are_kept_as_breaks() {
        let doc = parse_lrc("[00:01.00]One\n[00:02.00]\n[00:03.00]Two");
        assert_eq!(doc.lines.len(), 3);
        assert_eq!(doc.lines[1].text, "");
    }

    #[test]
    fn rejects_invalid_seconds() {
        assert_eq!(parse_time("01:75.00"), None);
        assert_eq!(parse_time("1:05"), Some(65_000));
    }
}
