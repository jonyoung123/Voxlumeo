//! The bounded, session-only suggestion queue: one source of truth for
//! recognition candidates. Deduplicates repeated evidence, suppresses
//! dismissed/snoozed items for a while, expires stale unreviewed items and
//! never grows without bound. Nothing here is ever persisted.

use std::collections::HashMap;

use serde::Serialize;

use crate::presentation::content::{ContentKind, ContentRef};
use crate::text::index::MatchQuality;

/// How the evidence matched. `Reference` is an explicitly spoken reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CandidateMethod {
    /// A recording identified by an online fingerprint provider.
    Recording,
    Reference,
    Exact,
    Partial,
    Approximate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CandidateSource {
    /// Local transcription matched against a local, authorised text.
    LocalText,
    /// An opt-in online fingerprint of recorded music (experimental).
    Fingerprint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CandidateStatus {
    Pending,
    Previewed,
    Queued,
    Live,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Alternative {
    pub title: String,
    pub excerpt: String,
    pub quality: MatchQuality,
    pub content: ContentRef,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub session_id: String,
    pub kind: ContentKind,
    pub source: CandidateSource,
    pub title: String,
    pub subtitle: String,
    /// The matching text from the local source (actual text, never generated).
    pub excerpt: String,
    pub highlights: Vec<[u32; 2]>,
    /// The words heard that produced the match (bounded, session-only).
    pub heard: String,
    pub method: CandidateMethod,
    pub quality: MatchQuality,
    pub content: ContentRef,
    /// Session time in milliseconds (active listening time).
    pub first_seen_ms: u64,
    pub last_seen_ms: u64,
    pub hits: u32,
    pub status: CandidateStatus,
    pub alternatives: Vec<Alternative>,
}

/// A fresh match from the matcher, before it is merged into the queue.
#[derive(Debug, Clone)]
pub struct Proposal {
    pub kind: ContentKind,
    pub source: CandidateSource,
    pub title: String,
    pub subtitle: String,
    pub excerpt: String,
    pub highlights: Vec<[u32; 2]>,
    pub heard: String,
    pub method: CandidateMethod,
    pub quality: MatchQuality,
    pub content: ContentRef,
    pub alternatives: Vec<Alternative>,
}

pub const MAX_CANDIDATES: usize = 24;
pub const PENDING_TTL_MS: u64 = 3 * 60_000;
pub const PREVIEWED_TTL_MS: u64 = 10 * 60_000;
pub const DISMISS_SUPPRESS_MS: u64 = 10 * 60_000;
pub const SNOOZE_MS: u64 = 3 * 60_000;
const MAX_SUPPRESSED: usize = 128;
pub const MAX_ALTERNATIVES: usize = 3;

/// Identity used for deduplication and suppression. Scripture keys are per
/// chapter; overlapping verse ranges in the same chapter are the same item.
fn identity(content: &ContentRef) -> (String, Option<(u16, u16)>) {
    match content {
        ContentRef::Scripture {
            book,
            chapter,
            verse_start,
            verse_end,
            ..
        } => (
            format!("s:{book}:{chapter}"),
            Some((*verse_start, *verse_end)),
        ),
        ContentRef::Song { song_id, .. } => (format!("m:{song_id}"), None),
        ContentRef::Edited { base, .. } => identity(base),
        ContentRef::Book {
            book_id,
            chapter,
            paragraph_start,
            ..
        } => (format!("b:{book_id}:{chapter}:{paragraph_start}"), None),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relation {
    Different,
    /// The same item (or overlapping verses).
    Same,
    /// Neighbouring verses of the same chapter: a quotation running on, or
    /// a repeated phrase that also occurs in the next verse. Treated as the
    /// same card, but never allowed to replace its content.
    Adjacent,
}

fn relation(a: &ContentRef, b: &ContentRef) -> Relation {
    let (ka, ra) = identity(a);
    let (kb, rb) = identity(b);
    if ka != kb {
        return Relation::Different;
    }
    match (ra, rb) {
        (Some((s1, e1)), Some((s2, e2))) if s1 <= e2 && s2 <= e1 => Relation::Same,
        (Some((s1, e1)), Some((s2, e2))) if s2 == e1 + 1 || s1 == e2 + 1 => Relation::Adjacent,
        (Some(_), Some(_)) => Relation::Different,
        _ => Relation::Same,
    }
}

fn same_item(a: &ContentRef, b: &ContentRef) -> bool {
    relation(a, b) != Relation::Different
}

fn method_rank(method: CandidateMethod) -> u8 {
    match method {
        CandidateMethod::Recording | CandidateMethod::Reference => 3,
        CandidateMethod::Exact => 3,
        CandidateMethod::Partial => 2,
        CandidateMethod::Approximate => 1,
    }
}

struct Suppression {
    content: ContentRef,
    until_ms: u64,
}

pub struct SuggestionQueue {
    session_id: String,
    next_id: u64,
    items: Vec<Candidate>,
    suppressed: Vec<Suppression>,
}

impl SuggestionQueue {
    pub fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_owned(),
            next_id: 1,
            items: Vec::new(),
            suppressed: Vec::new(),
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Ranked view: live/queued/previewed first, then quality, then recency.
    pub fn snapshot(&self) -> Vec<Candidate> {
        let mut items = self.items.clone();
        items.sort_by(|a, b| {
            pinned(b.status)
                .cmp(&pinned(a.status))
                .then(b.quality.cmp(&a.quality))
                .then(method_rank(b.method).cmp(&method_rank(a.method)))
                .then(b.last_seen_ms.cmp(&a.last_seen_ms))
        });
        items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn is_suppressed(&self, content: &ContentRef, now_ms: u64) -> bool {
        self.suppressed
            .iter()
            .any(|s| s.until_ms > now_ms && same_item(&s.content, content))
    }

    /// Merge a proposal. Returns true when the visible queue changed.
    pub fn propose(&mut self, proposal: Proposal, now_ms: u64) -> bool {
        if self.is_suppressed(&proposal.content, now_ms) {
            return false;
        }
        // "John chapter three" first suggests the chapter; when the verse
        // follows ("… verse sixteen") that same card becomes the verse,
        // instead of a second card appearing.
        if proposal.method == CandidateMethod::Reference
            && proposal.quality == MatchQuality::Strong
            && !self
                .items
                .iter()
                .any(|c| same_item(&c.content, &proposal.content))
            && let Some(existing) = self.items.iter_mut().find(|c| {
                c.status == CandidateStatus::Pending
                    && c.method == CandidateMethod::Reference
                    && c.quality < MatchQuality::Strong
                    && identity(&c.content).0 == identity(&proposal.content).0
            })
        {
            existing.last_seen_ms = now_ms;
            existing.hits = existing.hits.saturating_add(1);
            existing.title = proposal.title;
            existing.subtitle = proposal.subtitle;
            existing.excerpt = proposal.excerpt;
            existing.highlights = proposal.highlights;
            existing.heard = proposal.heard;
            existing.quality = proposal.quality;
            existing.content = proposal.content;
            existing.alternatives = proposal.alternatives;
            return true;
        }
        if let Some(existing) = self
            .items
            .iter_mut()
            .find(|c| same_item(&c.content, &proposal.content))
        {
            let adjacent = relation(&existing.content, &proposal.content) == Relation::Adjacent;
            existing.last_seen_ms = now_ms;
            existing.hits = existing.hits.saturating_add(1);
            // Repeated evidence may strengthen a card, never weaken it. The
            // content itself changes only while nobody has acted on it, and
            // never to a neighbouring verse.
            let better = !adjacent
                && (proposal.quality, method_rank(proposal.method))
                    > (existing.quality, method_rank(existing.method));
            if better && existing.status == CandidateStatus::Pending {
                existing.title = proposal.title;
                existing.subtitle = proposal.subtitle;
                existing.excerpt = proposal.excerpt;
                existing.highlights = proposal.highlights;
                existing.method = proposal.method;
                existing.quality = proposal.quality;
                existing.content = proposal.content;
                existing.alternatives = proposal.alternatives;
            }
            if better || existing.status == CandidateStatus::Pending {
                existing.heard = proposal.heard;
            }
            return true;
        }
        if self.items.len() >= MAX_CANDIDATES && !self.evict_one() {
            return false;
        }
        let id = format!("c{:x}", self.next_id);
        self.next_id += 1;
        self.items.push(Candidate {
            id,
            session_id: self.session_id.clone(),
            kind: proposal.kind,
            source: proposal.source,
            title: proposal.title,
            subtitle: proposal.subtitle,
            excerpt: proposal.excerpt,
            highlights: proposal.highlights,
            heard: proposal.heard,
            method: proposal.method,
            quality: proposal.quality,
            content: proposal.content,
            first_seen_ms: now_ms,
            last_seen_ms: now_ms,
            hits: 1,
            status: CandidateStatus::Pending,
            alternatives: proposal.alternatives,
        });
        true
    }

    /// Drop the oldest, weakest pending item to make room.
    fn evict_one(&mut self) -> bool {
        let victim = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, c)| c.status == CandidateStatus::Pending)
            .min_by(|(_, a), (_, b)| {
                a.quality
                    .cmp(&b.quality)
                    .then(a.last_seen_ms.cmp(&b.last_seen_ms))
            })
            .map(|(i, _)| i);
        match victim {
            Some(i) => {
                self.items.remove(i);
                true
            }
            None => false,
        }
    }

    /// Expire stale unreviewed items and finished suppressions.
    pub fn expire(&mut self, now_ms: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|c| match c.status {
            CandidateStatus::Pending => now_ms.saturating_sub(c.last_seen_ms) < PENDING_TTL_MS,
            CandidateStatus::Previewed => now_ms.saturating_sub(c.last_seen_ms) < PREVIEWED_TTL_MS,
            CandidateStatus::Queued | CandidateStatus::Live => true,
        });
        self.suppressed.retain(|s| s.until_ms > now_ms);
        before != self.items.len()
    }

    fn suppress(&mut self, content: ContentRef, until_ms: u64) {
        if self.suppressed.len() >= MAX_SUPPRESSED {
            self.suppressed.sort_by_key(|s| s.until_ms);
            self.suppressed.remove(0);
        }
        self.suppressed.push(Suppression { content, until_ms });
    }

    fn take(&mut self, id: &str) -> Option<Candidate> {
        let index = self.items.iter().position(|c| c.id == id)?;
        Some(self.items.remove(index))
    }

    pub fn dismiss(&mut self, id: &str, now_ms: u64) -> bool {
        match self.take(id) {
            Some(c) => {
                self.suppress(c.content, now_ms + DISMISS_SUPPRESS_MS);
                true
            }
            None => false,
        }
    }

    pub fn get(&self, id: &str) -> Option<&Candidate> {
        self.items.iter().find(|c| c.id == id)
    }

    /// Dismiss every suggestion that matches (e.g. the cards from a recording
    /// the operator marked as wrong). Returns whether any was removed.
    pub fn dismiss_where(&mut self, matches: impl Fn(&Candidate) -> bool, now_ms: u64) -> bool {
        let ids: Vec<String> = self
            .items
            .iter()
            .filter(|c| matches(c))
            .map(|c| c.id.clone())
            .collect();
        let mut any = false;
        for id in ids {
            any |= self.dismiss(&id, now_ms);
        }
        any
    }

    pub fn snooze(&mut self, id: &str, now_ms: u64) -> bool {
        match self.take(id) {
            Some(c) => {
                self.suppress(c.content, now_ms + SNOOZE_MS);
                true
            }
            None => false,
        }
    }

    pub fn mark(&mut self, id: &str, status: CandidateStatus, now_ms: u64) -> bool {
        match self.items.iter_mut().find(|c| c.id == id) {
            Some(c) => {
                // Status only moves forward (a queued item is not "unqueued"
                // by previewing it again).
                if status_rank(status) > status_rank(c.status) {
                    c.status = status;
                }
                c.last_seen_ms = now_ms;
                true
            }
            None => false,
        }
    }

    /// Bounded count of identities currently suppressed (tests/metrics).
    pub fn suppressed_len(&self) -> usize {
        self.suppressed.len()
    }
}

fn status_rank(status: CandidateStatus) -> u8 {
    match status {
        CandidateStatus::Pending => 0,
        CandidateStatus::Previewed => 1,
        CandidateStatus::Queued => 2,
        CandidateStatus::Live => 3,
    }
}

fn pinned(status: CandidateStatus) -> u8 {
    status_rank(status)
}

/// Group helper for metrics: candidates per kind.
pub fn count_by_kind(items: &[Candidate]) -> HashMap<&'static str, usize> {
    let mut counts = HashMap::new();
    for c in items {
        let key = match c.kind {
            ContentKind::Scripture => "scripture",
            ContentKind::Song => "song",
            ContentKind::Book => "book",
        };
        *counts.entry(key).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verse(start: u16, end: u16) -> ContentRef {
        ContentRef::Scripture {
            edition: "web".into(),
            book: "JHN".into(),
            chapter: 3,
            verse_start: start,
            verse_end: end,
        }
    }

    fn proposal(content: ContentRef, quality: MatchQuality) -> Proposal {
        Proposal {
            kind: ContentKind::Scripture,
            source: CandidateSource::LocalText,
            title: "John 3".into(),
            subtitle: String::new(),
            excerpt: "For God so loved the world".into(),
            highlights: vec![],
            heard: "for god so loved the world".into(),
            method: CandidateMethod::Partial,
            quality,
            content,
            alternatives: vec![],
        }
    }

    #[test]
    fn deduplicates_overlapping_windows_and_strengthens_cards() {
        let mut q = SuggestionQueue::new("s");
        assert!(q.propose(proposal(verse(16, 16), MatchQuality::Good), 1_000));
        assert!(q.propose(proposal(verse(16, 17), MatchQuality::Strong), 4_000));
        assert_eq!(q.len(), 1);
        let c = &q.snapshot()[0];
        assert_eq!(c.hits, 2);
        assert_eq!(c.quality, MatchQuality::Strong);
        assert_eq!(c.content, verse(16, 17));
        assert_eq!(c.first_seen_ms, 1_000);
        assert_eq!(c.last_seen_ms, 4_000);
        // A different chapter range is a different card.
        q.propose(proposal(verse(1, 2), MatchQuality::Good), 5_000);
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn a_called_chapter_card_becomes_the_verse_when_it_is_called() {
        let mut q = SuggestionQueue::new("s");
        let mut chapter = proposal(verse(1, 3), MatchQuality::Good);
        chapter.method = CandidateMethod::Reference;
        assert!(q.propose(chapter.clone(), 1_000));
        let mut called = proposal(verse(16, 16), MatchQuality::Strong);
        called.method = CandidateMethod::Reference;
        called.title = "John 3:16".into();
        assert!(q.propose(called.clone(), 2_000));
        assert_eq!(q.len(), 1, "upgraded in place, not a second card");
        let c = &q.snapshot()[0];
        assert_eq!(
            (c.content.clone(), c.title.as_str(), c.quality),
            (verse(16, 16), "John 3:16", MatchQuality::Strong)
        );
        // A card the operator already acted on is never changed under them.
        let mut q = SuggestionQueue::new("s");
        q.propose(chapter, 1_000);
        let id = q.snapshot()[0].id.clone();
        q.mark(&id, CandidateStatus::Previewed, 1_500);
        q.propose(called, 2_000);
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn a_neighbouring_verse_joins_the_card_without_replacing_it() {
        let mut q = SuggestionQueue::new("s");
        q.propose(proposal(verse(16, 16), MatchQuality::Strong), 0);
        let mut next = proposal(verse(15, 15), MatchQuality::Strong);
        next.method = CandidateMethod::Exact;
        q.propose(next, 1_000);
        let snap = q.snapshot();
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[0].content, verse(16, 16));
        assert_eq!(snap[0].hits, 2);
        // Two verses apart is a different card.
        q.propose(proposal(verse(18, 18), MatchQuality::Good), 2_000);
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn dismissed_items_stay_away_for_a_while() {
        let mut q = SuggestionQueue::new("s");
        q.propose(proposal(verse(16, 16), MatchQuality::Good), 0);
        let id = q.snapshot()[0].id.clone();
        assert!(q.dismiss(&id, 1_000));
        assert!(!q.propose(proposal(verse(16, 16), MatchQuality::Strong), 2_000));
        assert!(q.is_empty());
        // After the suppression window it may return.
        let later = 1_000 + DISMISS_SUPPRESS_MS + 1;
        q.expire(later);
        assert!(q.propose(proposal(verse(16, 16), MatchQuality::Good), later));
        assert_eq!(q.suppressed_len(), 0);
    }

    #[test]
    fn snooze_is_shorter_than_dismiss() {
        let mut q = SuggestionQueue::new("s");
        q.propose(proposal(verse(16, 16), MatchQuality::Good), 0);
        let id = q.snapshot()[0].id.clone();
        q.snooze(&id, 0);
        assert!(!q.propose(proposal(verse(16, 16), MatchQuality::Good), SNOOZE_MS - 1));
        assert!(q.propose(proposal(verse(16, 16), MatchQuality::Good), SNOOZE_MS + 1));
    }

    #[test]
    fn expires_pending_but_keeps_queued_and_live() {
        let mut q = SuggestionQueue::new("s");
        q.propose(proposal(verse(1, 1), MatchQuality::Good), 0);
        q.propose(proposal(verse(5, 5), MatchQuality::Good), 0);
        let queued = q.snapshot()[1].id.clone();
        q.mark(&queued, CandidateStatus::Queued, 0);
        assert!(q.expire(PENDING_TTL_MS + 1));
        let left = q.snapshot();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].status, CandidateStatus::Queued);
    }

    #[test]
    fn stays_bounded_and_never_evicts_items_the_operator_acted_on() {
        let mut q = SuggestionQueue::new("s");
        for i in 0..(MAX_CANDIDATES as u16 + 10) {
            let content = ContentRef::Song {
                song_id: format!("song-{i}"),
                lines_per_block: None,
            };
            q.propose(proposal(content, MatchQuality::Good), i as u64);
            if i == 0 {
                let id = q.snapshot()[0].id.clone();
                q.mark(&id, CandidateStatus::Queued, 0);
            }
        }
        assert_eq!(q.len(), MAX_CANDIDATES);
        assert!(
            q.snapshot()
                .iter()
                .any(|c| c.status == CandidateStatus::Queued)
        );
    }

    #[test]
    fn status_only_moves_forward_and_ranks_first() {
        let mut q = SuggestionQueue::new("s");
        q.propose(proposal(verse(1, 1), MatchQuality::Strong), 0);
        q.propose(proposal(verse(9, 9), MatchQuality::Good), 0);
        let weak = q.snapshot()[1].id.clone();
        q.mark(&weak, CandidateStatus::Queued, 1);
        q.mark(&weak, CandidateStatus::Previewed, 2);
        let snap = q.snapshot();
        assert_eq!(snap[0].id, weak);
        assert_eq!(snap[0].status, CandidateStatus::Queued);
    }
}
