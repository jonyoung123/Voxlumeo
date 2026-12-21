//! Scripture reference parsing for typed and spoken forms:
//! "John 3:16", "jn 3 16", "1 Cor 13:4-7", "First Corinthians thirteen four
//! to seven", "Psalm one hundred and nineteen verse one", "Jude 5".
//!
//! Chapter bounds are checked against the catalogue here; verse bounds are
//! edition-specific and checked when the reference is resolved.

use super::catalog::Catalog;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedReference {
    pub book: usize,
    pub chapter: u16,
    pub verse_start: Option<u16>,
    pub verse_end: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseOutcome {
    pub reference: ParsedReference,
    /// True when the whole input was the reference (no extra words).
    pub complete: bool,
}

fn split_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut kind = 0u8; // 1 = letters, 2 = digits
    let flush = |current: &mut String, tokens: &mut Vec<String>| {
        if !current.is_empty() {
            tokens.push(std::mem::take(current));
        }
    };
    for c in input.chars().flat_map(char::to_lowercase) {
        let k = if c.is_ascii_digit() {
            2
        } else if c.is_alphabetic() {
            1
        } else {
            0
        };
        if k == 0 {
            flush(&mut current, &mut tokens);
            match c {
                ':' | '.' | ',' => tokens.push(":".into()),
                '-' | '–' | '—' => tokens.push("-".into()),
                _ => {}
            }
            kind = 0;
            continue;
        }
        if k != kind {
            flush(&mut current, &mut tokens);
        }
        current.push(c);
        kind = k;
    }
    flush(&mut current, &mut tokens);
    // "1st", "2nd", "3rd": drop the ordinal suffix after digits.
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    for token in tokens {
        if matches!(token.as_str(), "st" | "nd" | "rd" | "th")
            && out
                .last()
                .is_some_and(|t| t.chars().all(|c| c.is_ascii_digit()))
        {
            continue;
        }
        out.push(token);
    }
    out
}

fn unit(word: &str) -> Option<u32> {
    Some(match word {
        "zero" => 0,
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        _ => return None,
    })
}

fn teen(word: &str) -> Option<u32> {
    Some(match word {
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        _ => return None,
    })
}

fn tens(word: &str) -> Option<u32> {
    Some(match word {
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None,
    })
}

/// Parse a number (digits or English words) at `i`; returns (value, next index).
fn parse_number(tokens: &[String], i: usize) -> Option<(u32, usize)> {
    let token = tokens.get(i)?;
    if token.chars().all(|c| c.is_ascii_digit()) {
        return token.parse().ok().map(|n| (n, i + 1));
    }
    let below_hundred = |j: usize| -> Option<(u32, usize)> {
        let word = tokens.get(j)?;
        if let Some(t) = tens(word) {
            if let Some(u) = tokens.get(j + 1).and_then(|w| unit(w)).filter(|u| *u > 0) {
                return Some((t + u, j + 2));
            }
            return Some((t, j + 1));
        }
        teen(word).or_else(|| unit(word)).map(|n| (n, j + 1))
    };
    let (mut value, mut next) = if token == "a" && tokens.get(i + 1).is_some_and(|w| w == "hundred")
    {
        (1, i + 1)
    } else {
        below_hundred(i)?
    };
    if tokens.get(next).is_some_and(|w| w == "hundred") && value < 10 {
        value *= 100;
        next += 1;
        if tokens.get(next).is_some_and(|w| w == "and")
            && let Some((rest, after)) = below_hundred(next + 1)
        {
            return Some((value + rest, after));
        }
        if let Some((rest, after)) = below_hundred(next) {
            return Some((value + rest, after));
        }
    }
    Some((value, next))
}

/// Does `token` mean the numeral `n` in a numbered book name ("1 John")?
fn numeral_matches(token: &str, n: &str) -> bool {
    match n {
        "1" => matches!(token, "1" | "i" | "first" | "one"),
        "2" => matches!(token, "2" | "ii" | "second" | "two"),
        "3" => matches!(token, "3" | "iii" | "third" | "three"),
        _ => token == n,
    }
}

fn match_book(catalog: &Catalog, tokens: &[String], start: usize) -> Option<(usize, usize)> {
    let mut i = start;
    // Fillers: "the book of", "book of", "saint".
    while let Some(t) = tokens.get(i) {
        if matches!(t.as_str(), "the" | "book" | "of" | "saint" | "st") {
            i += 1;
        } else {
            break;
        }
    }
    for (alias, book) in &catalog.aliases {
        if i + alias.len() > tokens.len() {
            continue;
        }
        let matched = alias.iter().enumerate().all(|(k, part)| {
            let token = &tokens[i + k];
            if k == 0 && part.chars().all(|c| c.is_ascii_digit()) {
                numeral_matches(token, part)
            } else {
                token == part
            }
        });
        if matched {
            return Some((*book, i + alias.len()));
        }
    }
    None
}

fn skip(tokens: &[String], mut i: usize, words: &[&str]) -> usize {
    while tokens.get(i).is_some_and(|t| words.contains(&t.as_str())) {
        i += 1;
    }
    i
}

/// Parse a reference starting at token `start`; returns it and the next index.
fn parse_at(
    catalog: &Catalog,
    tokens: &[String],
    start: usize,
) -> Option<(ParsedReference, usize)> {
    let (book, after_book) = match_book(catalog, tokens, start)?;
    let info = &catalog.books[book];
    let mut i = skip(tokens, after_book, &["chapter", "chapters", "ch", "chap"]);
    let explicit_chapter = i != after_book;
    let (first, next) = parse_number(tokens, i)?;
    i = next;

    let verse_words = [":", "verse", "verses", "vs", "v"];
    let after_sep = skip(tokens, i, &verse_words);
    let mut verse_start = None;
    if let Some((v, next)) = parse_number(tokens, after_sep) {
        verse_start = Some(v);
        i = next;
    }

    let mut chapter = first;
    if verse_start.is_none() && info.chapters == 1 && !explicit_chapter {
        // "Jude 5" means verse 5 of the only chapter.
        chapter = 1;
        verse_start = Some(first);
    }

    let mut verse_end = None;
    if verse_start.is_some() {
        let range_at = skip(tokens, i, &["-", "to", "through", "thru", "and"]);
        if range_at != i {
            let range_at = skip(tokens, range_at, &verse_words);
            if let Some((v, next)) = parse_number(tokens, range_at) {
                verse_end = Some(v);
                i = next;
            }
        }
    }

    if chapter == 0 || chapter > u32::from(info.chapters) {
        return None;
    }
    let verse_start = verse_start
        .filter(|v| (1..=200).contains(v))
        .map(|v| v as u16);
    let verse_end = match (verse_start, verse_end) {
        (Some(s), Some(e)) if e as u16 > s && e <= 200 => Some(e as u16),
        _ => None,
    };
    Some((
        ParsedReference {
            book,
            chapter: chapter as u16,
            verse_start,
            verse_end,
        },
        i,
    ))
}

/// Parse input that starts with a reference (search box, explicit references).
pub fn parse_reference(catalog: &Catalog, input: &str) -> Option<ParseOutcome> {
    let tokens = split_tokens(input);
    let (reference, end) = parse_at(catalog, &tokens, 0)?;
    let rest = &tokens[end..];
    Some(ParseOutcome {
        reference,
        complete: rest.iter().all(|t| t == ":" || t == "-"),
    })
}

/// Find every reference mentioned anywhere in free text (e.g. a transcript).
pub fn find_references(catalog: &Catalog, text: &str) -> Vec<ParsedReference> {
    let tokens = split_tokens(text);
    let mut found = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if let Some((reference, end)) = parse_at(catalog, &tokens, i) {
            found.push(reference);
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::assets::FsAssets;

    fn catalog() -> Catalog {
        Catalog::load(&FsAssets::source_tree()).expect("bundled catalogue")
    }

    type Parsed = (String, u16, Option<u16>, Option<u16>, bool);

    fn parse(input: &str) -> Option<Parsed> {
        let c = catalog();
        parse_reference(&c, input).map(|o| {
            let r = o.reference;
            (
                c.books[r.book].code.clone(),
                r.chapter,
                r.verse_start,
                r.verse_end,
                o.complete,
            )
        })
    }

    #[test]
    fn typed_references() {
        assert_eq!(
            parse("John 3:16"),
            Some(("JHN".into(), 3, Some(16), None, true))
        );
        assert_eq!(
            parse("jn 3 16"),
            Some(("JHN".into(), 3, Some(16), None, true))
        );
        assert_eq!(
            parse("1 Cor 13:4-7"),
            Some(("1CO".into(), 13, Some(4), Some(7), true))
        );
        assert_eq!(
            parse("1cor13.4"),
            Some(("1CO".into(), 13, Some(4), None, true))
        );
        assert_eq!(
            parse("Psalm 23"),
            Some(("PSA".into(), 23, None, None, true))
        );
        assert_eq!(
            parse("Song of Songs 2:4"),
            Some(("SNG".into(), 2, Some(4), None, true))
        );
        assert_eq!(
            parse("Rev 22:21"),
            Some(("REV".into(), 22, Some(21), None, true))
        );
    }

    #[test]
    fn spoken_references() {
        assert_eq!(
            parse("first corinthians thirteen verse four to seven"),
            Some(("1CO".into(), 13, Some(4), Some(7), true))
        );
        assert_eq!(
            parse("psalm one hundred and nineteen verse one hundred and five"),
            Some(("PSA".into(), 119, Some(105), None, true))
        );
        assert_eq!(
            parse("the book of John chapter three"),
            Some(("JHN".into(), 3, None, None, true))
        );
        assert_eq!(
            parse("second timothy 3 16"),
            Some(("2TI".into(), 3, Some(16), None, true))
        );
        assert_eq!(
            parse("1st John 4:8"),
            Some(("1JN".into(), 4, Some(8), None, true))
        );
        assert_eq!(
            parse("II Kings 2:11"),
            Some(("2KI".into(), 2, Some(11), None, true))
        );
    }

    #[test]
    fn single_chapter_books_take_a_verse() {
        assert_eq!(
            parse("Jude 24"),
            Some(("JUD".into(), 1, Some(24), None, true))
        );
        assert_eq!(
            parse("Philemon chapter 1"),
            Some(("PHM".into(), 1, None, None, true))
        );
    }

    #[test]
    fn rejects_out_of_range_chapters_and_non_references() {
        assert_eq!(parse("John 99:1"), None);
        assert_eq!(parse("Genesis"), None);
        assert_eq!(parse("for god so loved the world"), None);
    }

    #[test]
    fn reports_incomplete_inputs() {
        let (_, _, _, _, complete) = parse("John 3:16 for god so loved").unwrap();
        assert!(!complete);
    }

    #[test]
    fn finds_references_in_free_text() {
        let c = catalog();
        let found = find_references(
            &c,
            "As it says in Romans 8:28, and again in psalm twenty three.",
        );
        let codes: Vec<_> = found
            .iter()
            .map(|r| (c.books[r.book].code.as_str(), r.chapter))
            .collect();
        assert_eq!(codes, vec![("ROM", 8), ("PSA", 23)]);
    }
}
