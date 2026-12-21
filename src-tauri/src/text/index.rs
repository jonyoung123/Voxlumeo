//! In-memory inverted index with phrase-aware ranking.
//!
//! One implementation serves manual search and (from Phase 5) transcript
//! matching for every text corpus. Retrieval is two-stage:
//!
//! 1. **Shortlist**: documents sharing rare query terms, weighted by IDF.
//! 2. **Rescore**: term coverage, shared word pairs and the longest run of
//!    consecutive query words found in order. The longest run is what
//!    separates an exact or partial quotation from documents that merely
//!    use the same words.
//!
//! Scores are comparable within one corpus only. They are mapped to
//! qualitative bands (`MatchQuality`) before reaching the operator.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::normalize::{is_stopword, terms, tokenize};

/// How a result matched, from strongest to weakest evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchMethod {
    /// Every query word, in order, with nothing in between.
    Exact,
    /// A substantial run of the query appears in order.
    Partial,
    /// Most distinctive words are present but not in quoted order.
    Approximate,
    /// Shares search words only.
    Keyword,
}

/// Operator-facing match band. Raw scores are never shown as probabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchQuality {
    Weak,
    Good,
    Strong,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Score {
    pub value: f32,
    pub coverage: f32,
    pub longest_run: u32,
    pub method: MatchMethod,
}

impl Score {
    pub fn quality(&self) -> MatchQuality {
        match self.method {
            MatchMethod::Exact => MatchQuality::Strong,
            MatchMethod::Partial if self.longest_run >= 6 && self.coverage >= 0.75 => {
                MatchQuality::Strong
            }
            _ if self.value >= 0.55 => MatchQuality::Good,
            _ => MatchQuality::Weak,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub doc: u32,
    pub score: Score,
}

#[derive(Debug, Default)]
pub struct TextIndex {
    vocab: HashMap<String, u32>,
    docs: Vec<Box<[u32]>>,
    postings: Vec<Vec<u32>>,
    idf: Vec<f32>,
}

/// A query resolved against one index's vocabulary.
#[derive(Debug, Clone)]
pub struct PreparedQuery {
    /// Query terms in order; `None` for words the corpus never uses.
    seq: Vec<Option<u32>>,
    distinct: Vec<u32>,
    weight_total: f32,
    max_idf: f32,
    bigrams: HashSet<(u32, u32)>,
    pub term_set: HashSet<String>,
}

impl PreparedQuery {
    pub fn len(&self) -> usize {
        self.seq.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seq.is_empty()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SearchOptions {
    pub limit: usize,
    /// Results below this score are dropped (abstain rather than guess).
    pub min_score: f32,
    /// For one- or two-word queries, require every word to be present.
    pub require_all_short: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            limit: 20,
            min_score: 0.3,
            require_all_short: true,
        }
    }
}

const SHORTLIST: usize = 400;
/// Maximum query length considered (longer input is truncated).
pub const MAX_QUERY_TERMS: usize = 80;

impl TextIndex {
    pub fn build<I, S>(texts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut index = TextIndex::default();
        for text in texts {
            let ids: Box<[u32]> = terms(text.as_ref())
                .into_iter()
                .map(|term| index.intern(term))
                .collect();
            let doc = index.docs.len() as u32;
            let mut seen = HashSet::new();
            for &id in ids.iter() {
                if seen.insert(id) {
                    index.postings[id as usize].push(doc);
                }
            }
            index.docs.push(ids);
        }
        let n = index.docs.len().max(1) as f32;
        index.idf = index
            .postings
            .iter()
            .map(|p| ((n + 1.0) / (p.len() as f32 + 0.5)).ln().max(0.01))
            .collect();
        index
    }

    fn intern(&mut self, term: String) -> u32 {
        if let Some(&id) = self.vocab.get(&term) {
            return id;
        }
        let id = self.postings.len() as u32;
        self.vocab.insert(term, id);
        self.postings.push(Vec::new());
        id
    }

    pub fn len(&self) -> usize {
        self.docs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    pub fn prepare(&self, query: &str) -> PreparedQuery {
        let mut words = terms(query);
        words.truncate(MAX_QUERY_TERMS);
        let seq: Vec<Option<u32>> = words.iter().map(|w| self.vocab.get(w).copied()).collect();
        let max_idf = self.idf.iter().copied().fold(1.0f32, f32::max);
        let mut distinct = Vec::new();
        let mut seen_words = HashSet::new();
        let mut weight_total = 0.0;
        for (word, id) in words.iter().zip(&seq) {
            if !seen_words.insert(word.clone()) {
                continue;
            }
            match id {
                Some(id) => {
                    distinct.push(*id);
                    weight_total += self.idf[*id as usize];
                }
                // An unknown word is as distinctive as the rarest known one.
                None => weight_total += max_idf,
            }
        }
        let bigrams = seq
            .windows(2)
            .filter_map(|w| Some((w[0]?, w[1]?)))
            .collect();
        PreparedQuery {
            seq,
            distinct,
            weight_total,
            max_idf,
            bigrams,
            term_set: words.into_iter().collect(),
        }
    }

    pub fn search(&self, query: &PreparedQuery, options: SearchOptions) -> Vec<Hit> {
        if query.distinct.is_empty() || self.docs.is_empty() {
            return Vec::new();
        }
        let n = self.docs.len() as f32;
        // Shortlist on distinctive terms; very common words only help when the
        // query has nothing rarer.
        let mut by_rarity = query.distinct.clone();
        by_rarity.sort_by(|a, b| self.idf[*b as usize].total_cmp(&self.idf[*a as usize]));
        let mut acc = vec![0f32; self.docs.len()];
        for (rank, &term) in by_rarity.iter().enumerate() {
            let df = self.postings[term as usize].len() as f32;
            if rank >= 3 && df / n > 0.2 {
                continue;
            }
            let w = self.idf[term as usize];
            for &doc in &self.postings[term as usize] {
                acc[doc as usize] += w;
            }
        }
        let mut shortlist: Vec<u32> = (0..self.docs.len() as u32)
            .filter(|&d| acc[d as usize] > 0.0)
            .collect();
        shortlist.sort_by(|a, b| acc[*b as usize].total_cmp(&acc[*a as usize]).then(a.cmp(b)));
        shortlist.truncate(SHORTLIST);

        let short_query = query.seq.len() <= 2;
        let mut hits: Vec<Hit> = shortlist
            .into_iter()
            .filter_map(|doc| {
                let score = self.score_tokens(query, &self.docs[doc as usize]);
                if short_query && options.require_all_short && score.coverage < 0.999 {
                    return None;
                }
                let floor = if short_query { 0.0 } else { options.min_score };
                // A quotation-length query needs some words in their quoted
                // order; scattered shared words in a long paragraph are not
                // evidence (abstain rather than guess).
                let scattered = query.seq.len() >= 6
                    && (score.method == MatchMethod::Keyword
                        || (score.longest_run < 3 && score.coverage < 0.8));
                (score.value >= floor && !scattered).then_some(Hit { doc, score })
            })
            .collect();
        hits.sort_by(|a, b| {
            b.score
                .value
                .total_cmp(&a.score.value)
                .then(a.doc.cmp(&b.doc))
        });
        hits.truncate(options.limit);
        hits
    }

    /// Score a span made of several consecutive documents (e.g. a quotation
    /// that runs across two verses).
    pub fn score_span(&self, query: &PreparedQuery, docs: &[u32]) -> Score {
        let tokens: Vec<u32> = docs
            .iter()
            .flat_map(|d| self.docs[*d as usize].iter().copied())
            .collect();
        self.score_tokens(query, &tokens)
    }

    fn score_tokens(&self, query: &PreparedQuery, doc: &[u32]) -> Score {
        let doc_terms: HashSet<u32> = doc.iter().copied().collect();
        let matched: f32 = query
            .distinct
            .iter()
            .filter(|t| doc_terms.contains(t))
            .map(|t| self.idf[*t as usize])
            .sum();
        let coverage = if query.weight_total > 0.0 {
            matched / query.weight_total
        } else {
            0.0
        };
        // Word pairs and runs are weighted by rarity: "it was the" is weak
        // evidence, "only born son" is strong.
        let pair_weight = |(a, b): &(u32, u32)| self.idf[*a as usize] + self.idf[*b as usize];
        let bigram = if query.bigrams.is_empty() {
            coverage
        } else {
            let doc_bigrams: HashSet<(u32, u32)> = doc.windows(2).map(|w| (w[0], w[1])).collect();
            let total: f32 = query.bigrams.iter().map(pair_weight).sum();
            let hit: f32 = query
                .bigrams
                .iter()
                .filter(|b| doc_bigrams.contains(b))
                .map(pair_weight)
                .sum();
            if total > 0.0 { hit / total } else { 0.0 }
        };
        let (run, run_end) = longest_common_run(&query.seq, doc);
        let qlen = query.seq.len().max(1) as f32;
        let run_ratio = run as f32 / qlen;
        let run_weight: f32 = if run == 0 {
            0.0
        } else {
            query.seq[run_end + 1 - run as usize..=run_end]
                .iter()
                .map(|t| t.map_or(0.0, |t| self.idf[t as usize]))
                .sum()
        };
        let seq_weight: f32 = query
            .seq
            .iter()
            .map(|t| t.map_or(query.max_idf, |t| self.idf[t as usize]))
            .sum();
        let run_score = if seq_weight > 0.0 {
            run_weight / seq_weight
        } else {
            0.0
        };
        let value = 0.45 * coverage + 0.3 * bigram + 0.25 * run_score;
        let len = query.seq.len();
        let method = if len >= 3 && run as usize == len {
            MatchMethod::Exact
        } else if run >= 4 || (len >= 3 && run_ratio >= 0.6) {
            MatchMethod::Partial
        } else if len >= 4 && coverage >= 0.6 {
            MatchMethod::Approximate
        } else {
            MatchMethod::Keyword
        };
        Score {
            value,
            coverage,
            longest_run: run,
            method,
        }
    }
}

/// Longest run of consecutive query terms appearing contiguously in `doc`:
/// (length, index of the run's last term in the query).
fn longest_common_run(query: &[Option<u32>], doc: &[u32]) -> (u32, usize) {
    if query.is_empty() || doc.is_empty() {
        return (0, 0);
    }
    let mut prev = vec![0u32; doc.len() + 1];
    let mut cur = vec![0u32; doc.len() + 1];
    let mut best = (0, 0);
    for (i, q) in query.iter().enumerate() {
        for (j, d) in doc.iter().enumerate() {
            cur[j + 1] = if Some(*d) == *q { prev[j] + 1 } else { 0 };
            if cur[j + 1] > best.0 {
                best = (cur[j + 1], i);
            }
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    best
}

/// UTF-16 ranges of `text` to highlight as evidence for `query_terms`.
/// Consecutive matching words merge into one range; a lone stop word is
/// never highlighted on its own.
pub fn highlight_ranges(text: &str, query_terms: &HashSet<String>) -> Vec<[u32; 2]> {
    let tokens = tokenize(text);
    let mut ranges: Vec<[u32; 2]> = Vec::new();
    let mut group: Vec<usize> = Vec::new();
    let flush = |group: &mut Vec<usize>, ranges: &mut Vec<[u32; 2]>| {
        let meaningful = group.len() > 1 || group.iter().any(|&i| !is_stopword(&tokens[i].term));
        if meaningful && !group.is_empty() {
            ranges.push([tokens[group[0]].start, tokens[*group.last().unwrap()].end]);
        }
        group.clear();
    };
    for (i, token) in tokens.iter().enumerate() {
        if query_terms.contains(&token.term) {
            group.push(i);
        } else {
            flush(&mut group, &mut ranges);
        }
    }
    flush(&mut group, &mut ranges);
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus() -> TextIndex {
        TextIndex::build([
            "In the beginning God created the heavens and the earth.",
            "For God so loved the world, that he gave his one and only Son.",
            "The world and its desires pass away.",
            "God is love, and he who remains in love remains in God.",
            "Love is patient and kind; love does not envy.",
        ])
    }

    #[test]
    fn exact_quotation_ranks_first_and_is_labelled_exact() {
        let index = corpus();
        let q = index.prepare("so loved the world that he gave");
        let hits = index.search(&q, SearchOptions::default());
        assert_eq!(hits[0].doc, 1);
        assert_eq!(hits[0].score.method, MatchMethod::Exact);
        assert_eq!(hits[0].score.quality(), MatchQuality::Strong);
    }

    #[test]
    fn short_queries_require_all_words() {
        let index = corpus();
        let q = index.prepare("love God");
        let docs: Vec<u32> = index
            .search(&q, SearchOptions::default())
            .iter()
            .map(|h| h.doc)
            .collect();
        assert!(docs.contains(&3));
        assert!(!docs.contains(&4), "doc 4 lacks 'God'");
    }

    #[test]
    fn unrelated_queries_abstain() {
        let index = corpus();
        let q = index.prepare("quarterly revenue projections for the shareholders meeting");
        assert!(index.search(&q, SearchOptions::default()).is_empty());
    }

    #[test]
    fn span_scoring_joins_documents() {
        let index = TextIndex::build(["he gave his only son", "that whoever believes should live"]);
        let q = index.prepare("his only son that whoever believes");
        let single = index.score_span(&q, &[0]);
        let joined = index.score_span(&q, &[0, 1]);
        assert!(joined.value > single.value);
        assert_eq!(joined.method, MatchMethod::Exact);
    }

    #[test]
    fn highlights_merge_runs_and_skip_lone_stopwords() {
        let text = "For God so loved the world";
        let set: HashSet<String> = ["god", "loved", "the", "world", "so"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let ranges = highlight_ranges(text, &set);
        assert_eq!(ranges, vec![[4, 26]]);
        let only_stop: HashSet<String> = ["the"].iter().map(|s| s.to_string()).collect();
        assert!(highlight_ranges(text, &only_stop).is_empty());
    }
}
