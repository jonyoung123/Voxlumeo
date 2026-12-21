//! Text normalisation shared by every matcher (Scripture, hymns, books).
//!
//! The same `fold_word` runs on indexed text and on queries, so archaic and
//! modern forms meet in the middle ("believeth" and "believes" both become
//! "believe"; "thee"/"thou"/"ye" become "you"). Folding is deliberately light:
//! exact-quote detection works on the folded sequence, and evidence is always
//! shown against the original, unmodified text.

/// A word of the original text with its span in UTF-16 code units, so the
/// frontend can highlight it with plain `String.slice` offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub term: String,
    pub start: u32,
    pub end: u32,
}

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’' | '‘' | 'ʼ')
}

/// Split text into folded words with their UTF-16 spans. Apostrophes inside
/// words are dropped ("God’s" → "gods" → "god"); any other non-alphanumeric
/// character separates words.
pub fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    let mut start = 0u32;
    let mut offset = 0u32;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let width = c.len_utf16() as u32;
        if c.is_alphanumeric() {
            if word.is_empty() {
                start = offset;
            }
            word.extend(c.to_lowercase());
        } else if is_apostrophe(c)
            && !word.is_empty()
            && chars.peek().is_some_and(|n| n.is_alphanumeric())
        {
            // Inside a word: skip the apostrophe, keep the word going.
        } else if !word.is_empty() {
            tokens.push(Token {
                term: fold_word(&word),
                start,
                end: offset,
            });
            word.clear();
        }
        offset += width;
    }
    if !word.is_empty() {
        tokens.push(Token {
            term: fold_word(&word),
            start,
            end: offset,
        });
    }
    tokens
}

/// Folded terms only (no spans).
pub fn terms(text: &str) -> Vec<String> {
    tokenize(text).into_iter().map(|t| t.term).collect()
}

/// Canonical form of one lower-case word.
pub fn fold_word(word: &str) -> String {
    let mapped = match word {
        "thee" | "thou" | "ye" => "you",
        "thy" | "thine" => "your",
        "hath" => "has",
        "doth" => "does",
        "shalt" => "shall",
        "wilt" => "will",
        "saith" => "says",
        "unto" => "to",
        "art" => "are",
        // Editions render the divine name differently (KJV/BSB "LORD", WEB
        // "Yahweh", ASV/Darby/YLT "Jehovah"); fold them so cross-edition
        // quotes match.
        "yahweh" | "jehovah" => "lord",
        other => other,
    };
    stem(mapped)
}

/// Conservative suffix folding. Symmetric by construction (queries and text
/// go through the same function), so it only has to be consistent, not
/// linguistically correct.
fn stem(word: &str) -> String {
    let mut w = word.to_owned();
    if w.chars().count() >= 6 && w.ends_with("eth") {
        w.truncate(w.len() - 3);
        w.push_str("es");
    }
    if w.len() > 3
        && w.ends_with('s')
        && !w.ends_with("ss")
        && !w.ends_with("us")
        && !w.ends_with("is")
    {
        w.pop();
    }
    w
}

/// Very common English words. They still count for exact-quote evidence but
/// are never highlighted on their own.
pub fn is_stopword(term: &str) -> bool {
    matches!(
        term,
        "the"
            | "and"
            | "of"
            | "a"
            | "an"
            | "to"
            | "in"
            | "that"
            | "is"
            | "it"
            | "for"
            | "be"
            | "with"
            | "as"
            | "on"
            | "at"
            | "by"
            | "he"
            | "she"
            | "they"
            | "we"
            | "i"
            | "you"
            | "your"
            | "his"
            | "her"
            | "their"
            | "our"
            | "my"
            | "me"
            | "him"
            | "them"
            | "us"
            | "but"
            | "or"
            | "not"
            | "are"
            | "was"
            | "were"
            | "has"
            | "have"
            | "so"
            | "all"
            | "from"
            | "which"
            | "who"
            | "will"
            | "shall"
            | "this"
            | "these"
            | "there"
            | "then"
            | "when"
            | "what"
            | "if"
            | "no"
            | "do"
            | "doe"
            | "o"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_archaic_and_modern_forms_together() {
        assert_eq!(
            terms("whosoever believeth in him"),
            terms("whosoever believes in him")
        );
        assert_eq!(fold_word("thee"), "you");
        assert_eq!(terms("God’s Spirit"), vec!["god", "spirit"]);
        assert_eq!(fold_word("jesus"), "jesus");
        assert_eq!(fold_word("this"), "this");
    }

    #[test]
    fn spans_are_utf16_offsets_into_the_original() {
        let text = "“Let there be light,” and there was light.";
        let tokens = tokenize(text);
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let first = &tokens[0];
        let slice = String::from_utf16(&utf16[first.start as usize..first.end as usize]).unwrap();
        assert_eq!(slice, "Let");
        assert_eq!(tokens.last().unwrap().term, "light");
    }

    #[test]
    fn apostrophes_join_words_but_quotes_do_not() {
        let tokens = terms("'Twas grace; doesn’t 'quote'");
        assert_eq!(tokens, vec!["twa", "grace", "doesnt", "quote"]);
    }
}
