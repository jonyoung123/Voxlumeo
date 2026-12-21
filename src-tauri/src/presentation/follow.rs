//! Follow mode: move the live song or Scripture passage to the line or verse
//! being sung or read, from the local transcript (AGENTS.md §7: an optional,
//! operator-enabled follow mode with immediate manual override).
//!
//! - Off until the operator turns it on. It only ever moves *within* the item
//!   the operator took live (and, for Scripture, on to the next verse of the
//!   same chapter, as Next does). It never takes new content live.
//! - Any operator change to the program pauses it for [`RESUME_AFTER_MS`];
//!   then it continues from wherever the operator left the output.
//! - It does nothing while the output is blank or locked, or for books.
//! - Evidence is the last few words heard: a move needs matching word pairs,
//!   going back needs stronger evidence than going forward, and it never
//!   bounces straight back to the block it just left.
//!
//! The decision logic ([`Follower`]) is pure and clock-free (milliseconds
//! in, steps out) so it can be tested without audio.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::Serialize;

use super::content::{ContentKind, ContentRef, PresentableContent, resolve};
use super::program::{LiveView, Navigation};
use super::{PresentationState, ProgramUpdate};
use crate::content::ContentState;
use crate::text::normalize::{is_stopword, terms};

pub const EVENT_FOLLOW_STATUS: &str = "follow:status";
/// How long follow mode waits after the operator changes the program.
pub const RESUME_AFTER_MS: u64 = 5_000;
/// Words of the latest transcript that count as "being sung now".
const TAIL_WORDS: usize = 12;
/// At most one automatic move this often.
const MIN_GAP_MS: u64 = 1_200;
/// No automatic return to the block just left for this long.
const NO_RETURN_MS: u64 = 8_000;
/// Assumed length of the last line of a timed song (no next timestamp).
const DEFAULT_LINE_MS: u64 = 4_000;
/// Longest transcript text considered (a partial window is far shorter).
const MAX_HEARD_CHARS: usize = 2_000;

/// A block's words, prepared once per live item.
#[derive(Debug, Clone)]
struct BlockWords {
    terms: Vec<String>,
    /// Each word pair, with how many of the block's words it ends at (first occurrence).
    pairs: HashMap<String, usize>,
    content: HashSet<String>,
    last_pair: Option<String>,
}

fn pair(a: &str, b: &str) -> String {
    format!("{a} {b}")
}

fn prepare(lines: &[String]) -> BlockWords {
    let terms = terms(&lines.join(" "));
    let mut pairs = HashMap::new();
    for (i, w) in terms.windows(2).enumerate() {
        pairs.entry(pair(&w[0], &w[1])).or_insert(i + 2);
    }
    let content = terms.iter().filter(|t| !is_stopword(t)).cloned().collect();
    let last_pair =
        (terms.len() >= 2).then(|| pair(&terms[terms.len() - 2], &terms[terms.len() - 1]));
    BlockWords {
        terms,
        pairs,
        content,
        last_pair,
    }
}

/// How well the latest words match one block.
#[derive(Debug, Clone, Copy, Default)]
struct Hit {
    /// Enough matching word pairs to believe this block is being sung.
    confident: bool,
    /// Strong enough to go back to it.
    strong: bool,
    /// Position (1-based, within the tail) of the latest matching word; 0 = none.
    last: usize,
    /// Matching word pairs (the amount of evidence).
    pairs: usize,
    /// The latest words are this block's closing words.
    ends: bool,
    /// How far into the block (in words) the latest matching words are.
    at_word: usize,
}

fn hit(tail: &[String], block: &BlockWords) -> Hit {
    if tail.len() < 2 || block.terms.is_empty() {
        return Hit::default();
    }
    // A very short block ("Hallelujah", "Amen, amen"): the tail must end with it.
    if block.terms.len() <= 2 {
        let ends = tail.ends_with(&block.terms);
        return Hit {
            confident: ends,
            strong: ends,
            last: if ends { tail.len() } else { 0 },
            pairs: usize::from(ends),
            ends,
            at_word: if ends { block.terms.len() } else { 0 },
        };
    }
    let mut pairs = 0;
    let mut last = 0;
    let mut last_pair = None;
    let mut at_word = 0;
    for (i, w) in tail.windows(2).enumerate() {
        let p = pair(&w[0], &w[1]);
        if let Some(&at) = block.pairs.get(&p) {
            pairs += 1;
            last = i + 2;
            at_word = at;
            last_pair = Some(p);
        }
    }
    let shared: HashSet<&String> = tail.iter().filter(|t| block.content.contains(*t)).collect();
    let confident = pairs >= 2 || (pairs >= 1 && shared.len() >= 3);
    Hit {
        confident,
        strong: pairs >= 3,
        last,
        pairs,
        // Closing words heard as the very latest words (allow one stray word after).
        ends: confident
            && last + 1 >= tail.len()
            && last_pair.is_some()
            && last_pair == block.last_pair,
        at_word,
    }
}

/// What follow mode wants to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Show this block of the live item.
    To(usize),
    /// Continue to the next verse (past the end of the live passage).
    Continue,
}

/// A step, with where in the item the words were heard (to estimate the
/// playback position of a timed song).
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub step: Step,
    /// The block the latest words belong to and how far into it they are (0–1).
    heard_at: Option<(usize, f32)>,
}

impl Decision {
    /// Where a timed (LRC) recording is now, in milliseconds, or `None` when
    /// the item has no timing. `age_ms` is how long ago the words were heard.
    /// Never earlier than the start of the block being shown (so a timing
    /// follower agrees with the move).
    pub fn position_ms(&self, content: &PresentableContent, age_ms: u64) -> Option<u64> {
        let Step::To(target) = self.step else {
            return None;
        };
        let (block, fraction) = self.heard_at?;
        let start = content.blocks.get(block)?.start_ms?;
        let end = content
            .blocks
            .get(block + 1)
            .and_then(|b| b.start_ms)
            .filter(|e| *e > start)
            .unwrap_or(start + DEFAULT_LINE_MS);
        // The words of a line usually fill most, not all, of the time until the next one.
        let heard = start + ((end - start) as f32 * 0.9 * fraction.clamp(0.0, 1.0)) as u64;
        let shown = content.blocks.get(target)?.start_ms?;
        Some(heard.max(shown) + age_ms)
    }
}

fn fraction(h: &Hit, block: &BlockWords) -> f32 {
    h.at_word as f32 / block.terms.len().max(1) as f32
}

/// Choose where the output should be, given the latest words.
/// `blocks` are the live item's blocks, `next` the following verse (Scripture
/// only), `avoid` a block not to return to.
fn choose(
    blocks: &[BlockWords],
    current: usize,
    tail: &[String],
    next: Option<&BlockWords>,
    avoid: Option<usize>,
) -> Option<Decision> {
    let len = blocks.len();
    if current >= len {
        return None;
    }
    let here = hit(tail, &blocks[current]);
    // The latest words close the current block: move on, so the next line is
    // up as it begins.
    if here.ends {
        let heard_at = Some((current, 1.0));
        if current + 1 < len {
            return Some(Decision {
                step: Step::To(current + 1),
                heard_at,
            });
        }
        if next.is_some() {
            return Some(Decision {
                step: Step::Continue,
                heard_at: None,
            });
        }
        return None;
    }
    // Otherwise go where the latest confident evidence is, nearest forward first.
    let mut options: Vec<(Option<usize>, Hit)> = Vec::new();
    for i in [current + 1, current + 2] {
        if i < len {
            options.push((Some(i), hit(tail, &blocks[i])));
        }
    }
    if current + 1 >= len
        && let Some(n) = next
    {
        options.push((None, hit(tail, n)));
    }
    if let Some(i) = current.checked_sub(1)
        && avoid != Some(i)
    {
        let h = hit(tail, &blocks[i]);
        if h.strong {
            options.push((Some(i), h));
        }
    }
    // Later evidence wins; at the same word, more matching pairs win.
    let rank = |h: &Hit| (h.last, h.pairs);
    let floor = if here.confident { rank(&here) } else { (0, 0) };
    let mut best: Option<(Option<usize>, Hit)> = None;
    for (target, h) in options {
        let avoided = target.is_some() && target == avoid;
        if avoided || !h.confident || rank(&h) <= floor {
            continue;
        }
        if best.is_none_or(|(_, b)| rank(&h) > rank(&b)) {
            best = Some((target, h));
        }
    }
    // Nothing nearby, and the current block isn't what is heard: find the
    // place anywhere in the item (the operator turned Follow along on late,
    // or the singers jumped). This needs four words in a row; a repeated
    // block (a chorus) is taken at its next occurrence after the current one.
    if best.is_none() && !here.confident {
        let distance = |j: usize| (j + len - current) % len;
        for j in (0..len).filter(|j| *j != current && Some(*j) != avoid) {
            let h = hit(tail, &blocks[j]);
            if !h.strong {
                continue;
            }
            let better = match best {
                None => true,
                Some((Some(b), bh)) => {
                    rank(&h) > rank(&bh) || (rank(&h) == rank(&bh) && distance(j) < distance(b))
                }
                Some((None, _)) => false,
            };
            if better {
                best = Some((Some(j), h));
            }
        }
    }
    best.map(|(target, h)| match target {
        Some(i) => Decision {
            step: Step::To(i),
            heard_at: Some((i, fraction(&h, &blocks[i]))),
        },
        None => Decision {
            step: Step::Continue,
            heard_at: None,
        },
    })
}

/// The last [`TAIL_WORDS`] words of a transcript, normalised.
fn tail_of(heard: &str) -> Vec<String> {
    let cut = heard
        .char_indices()
        .nth(MAX_HEARD_CHARS)
        .map_or(heard, |(i, _)| &heard[..i]);
    let mut words = terms(cut);
    let start = words.len().saturating_sub(TAIL_WORDS);
    words.drain(..start);
    words
}

/// The following verse, resolved locally, for the end of a live passage.
#[derive(Debug, Clone)]
pub struct NextVerse {
    pub from: ContentRef,
    pub content: PresentableContent,
    words: BlockWords,
}

impl NextVerse {
    pub fn new(from: ContentRef, content: PresentableContent) -> Option<Self> {
        let first = content.blocks.first()?;
        let words = prepare(&first.lines);
        Some(Self {
            from,
            content,
            words,
        })
    }
}

/// Follow-mode decisions (pure; times are milliseconds on any monotonic clock).
#[derive(Debug, Default)]
pub struct Follower {
    enabled: bool,
    manual_until_ms: u64,
    last_move_ms: Option<u64>,
    /// The block left by the last automatic move, and when.
    left: Option<(usize, u64)>,
    /// Prepared blocks for the live item (keyed by its address, which changes
    /// whenever different content goes live).
    prepared: Option<(usize, Vec<BlockWords>)>,
}

impl Follower {
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.manual_until_ms = 0;
        self.left = None;
    }

    /// The operator changed the program: hold off for [`RESUME_AFTER_MS`].
    pub fn operator_acted(&mut self, now_ms: u64) {
        self.manual_until_ms = now_ms + RESUME_AFTER_MS;
        self.left = None;
    }

    pub fn resumes_in_ms(&self, now_ms: u64) -> Option<u64> {
        (self.enabled && now_ms < self.manual_until_ms).then(|| self.manual_until_ms - now_ms)
    }

    /// Whether follow mode may act on this live item at all.
    pub fn applies(live: &LiveView) -> bool {
        live.visible
            && !live.locked
            && live
                .content
                .as_ref()
                .is_some_and(|c| matches!(c.kind, ContentKind::Song | ContentKind::Scripture))
    }

    /// Decide on the latest transcript text. `next` is the following verse
    /// when the live passage is Scripture and it could be resolved.
    pub fn decide(
        &mut self,
        live: &LiveView,
        heard: &str,
        next: Option<&NextVerse>,
        now_ms: u64,
    ) -> Option<Decision> {
        if !self.enabled || now_ms < self.manual_until_ms || !Self::applies(live) {
            return None;
        }
        if self.last_move_ms.is_some_and(|t| now_ms < t + MIN_GAP_MS) {
            return None;
        }
        let content = live.content.as_ref()?;
        let key = Arc::as_ptr(content) as usize;
        if self.prepared.as_ref().is_none_or(|(k, _)| *k != key) {
            self.prepared = Some((
                key,
                content.blocks.iter().map(|b| prepare(&b.lines)).collect(),
            ));
            self.left = None;
        }
        let tail = tail_of(heard);
        let avoid = self
            .left
            .filter(|(_, at)| now_ms < at + NO_RETURN_MS)
            .map(|(b, _)| b);
        let blocks = &self.prepared.as_ref()?.1;
        let next_words = next
            .filter(|n| n.from == content.content_ref)
            .map(|n| &n.words);
        choose(blocks, live.block, &tail, next_words, avoid)
    }

    /// An automatic move happened (from `from_block`).
    pub fn moved(&mut self, from_block: usize, continued: bool, now_ms: u64) {
        self.last_move_ms = Some(now_ms);
        // After continuing to a new verse the old blocks no longer exist.
        self.left = (!continued).then_some((from_block, now_ms));
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FollowStatus {
    pub enabled: bool,
    /// Set while the operator's own change holds follow mode off.
    pub resumes_in_ms: Option<u64>,
}

/// Sent (before the program update) when follow mode moves the output, so a
/// timing follower can start or re-align from the line that was found.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FollowMoved {
    /// Program revision after the move.
    pub revision: u64,
    pub block_index: usize,
    /// Estimated playback position of a timed (LRC) song, in milliseconds, now.
    pub position_ms: Option<u64>,
}

pub const EVENT_FOLLOW_MOVED: &str = "follow:moved";

#[derive(Debug, Clone)]
pub enum FollowEvent {
    Status(FollowStatus),
    Moved(FollowMoved),
}

pub type FollowEmit = Arc<dyn Fn(FollowEvent) + Send + Sync>;
pub type Publish = Arc<dyn Fn(Option<ProgramUpdate>) + Send + Sync>;

/// Follow mode wired to the authoritative program state.
pub struct FollowService {
    presentation: Arc<PresentationState>,
    content: Arc<ContentState>,
    clock: Instant,
    follower: Mutex<Follower>,
    next: Mutex<Option<(ContentRef, Option<NextVerse>)>>,
    emit: FollowEmit,
    publish: Publish,
}

impl FollowService {
    pub fn new(
        presentation: Arc<PresentationState>,
        content: Arc<ContentState>,
        emit: FollowEmit,
        publish: Publish,
    ) -> Self {
        Self {
            presentation,
            content,
            clock: Instant::now(),
            follower: Mutex::new(Follower::default()),
            next: Mutex::new(None),
            emit,
            publish,
        }
    }

    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn follower(&self) -> std::sync::MutexGuard<'_, Follower> {
        self.follower.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> FollowStatus {
        let now = self.now();
        let f = self.follower();
        FollowStatus {
            enabled: f.enabled(),
            resumes_in_ms: f.resumes_in_ms(now),
        }
    }

    pub fn set_enabled(&self, enabled: bool) -> FollowStatus {
        self.follower().set_enabled(enabled);
        let status = self.status();
        (self.emit)(FollowEvent::Status(status.clone()));
        status
    }

    /// Called by every operator program command.
    pub fn operator_acted(&self) {
        let now = self.now();
        let enabled = {
            let mut f = self.follower();
            f.operator_acted(now);
            f.enabled()
        };
        if enabled {
            (self.emit)(FollowEvent::Status(self.status()));
        }
    }

    /// The following verse of a live passage, resolved once per passage from
    /// a local edition. Online editions are not looked ahead (no network
    /// request from follow mode); Next still continues them.
    fn next_verse(&self) -> Option<NextVerse> {
        let (from, next) = self
            .presentation
            .read(|p| p.continuation(Navigation::Next))
            .ok()??;
        let mut cache = self.next.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((key, verse)) = cache.as_ref()
            && *key == from
        {
            return verse.clone();
        }
        let verse = resolve(&self.content, &next)
            .ok()
            .and_then(|c| NextVerse::new(from.clone(), c));
        *cache = Some((from, verse.clone()));
        verse
    }

    /// Whether follow mode needs every transcript window now (also during
    /// instrumental music, when quick partial windows are normally skipped).
    pub fn wants_partials(&self) -> bool {
        self.follower().enabled()
            && self
                .presentation
                .read(|p| Follower::applies(&p.live()))
                .unwrap_or(false)
    }

    /// The latest transcript text (a partial or final window), heard `age_ms` ago.
    pub fn heard(&self, text: &str, age_ms: u64) {
        let Ok(live) = self.presentation.read(|p| p.live()) else {
            return;
        };
        let now = self.now();
        {
            let f = self.follower();
            if !f.enabled() || f.resumes_in_ms(now).is_some() || !Follower::applies(&live) {
                return;
            }
        }
        let at_end = live
            .content
            .as_ref()
            .is_some_and(|c| live.block + 1 >= c.blocks.len() && c.kind == ContentKind::Scripture);
        let next = if at_end { self.next_verse() } else { None };
        let Some(decision) = self.follower().decide(&live, text, next.as_ref(), now) else {
            return;
        };
        let step = decision.step.clone();
        let expected = live.revision;
        // Applied only if nothing changed since the decision (an operator
        // action in between wins).
        let result = self.presentation.apply(|p| match &step {
            _ if p.revision() != expected => Ok(false),
            Step::To(index) => p.navigate(Navigation::To { index: *index }, expected),
            Step::Continue => match &next {
                Some(n) => p
                    .continue_to(n.content.clone(), &n.from, false, expected)
                    .map(|()| true),
                None => Ok(false),
            },
        });
        if let Ok((true, update)) = result {
            self.follower()
                .moved(live.block, step == Step::Continue, now);
            if let (Some(update), Step::To(index)) = (&update, &step) {
                let position_ms = live
                    .content
                    .as_ref()
                    .and_then(|c| decision.position_ms(c, age_ms));
                (self.emit)(FollowEvent::Moved(FollowMoved {
                    revision: update.snapshot.revision,
                    block_index: *index,
                    position_ms,
                }));
            }
            (self.publish)(update);
        }
    }
}

impl crate::recognition::HeardListener for FollowService {
    fn wants_partials(&self) -> bool {
        FollowService::wants_partials(self)
    }

    fn heard(&self, text: &str, age_ms: u64) {
        FollowService::heard(self, text, age_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::content::ContentBlock;

    fn block(text: &str) -> ContentBlock {
        ContentBlock {
            label: String::new(),
            lines: text.split(" / ").map(str::to_owned).collect(),
            meta: String::new(),
            start_ms: None,
        }
    }

    fn song(blocks: &[&str]) -> Arc<PresentableContent> {
        Arc::new(PresentableContent {
            content_ref: ContentRef::Song {
                song_id: "s".into(),
                lines_per_block: None,
            },
            kind: ContentKind::Song,
            title: "Song".into(),
            subtitle: String::new(),
            blocks: blocks.iter().map(|b| block(b)).collect(),
            notice: None,
        })
    }

    fn live(content: &Arc<PresentableContent>, block: usize) -> LiveView {
        LiveView {
            revision: 1,
            visible: true,
            locked: false,
            content: Some(content.clone()),
            block,
        }
    }

    const HYMN: [&str; 4] = [
        "Amazing grace how sweet the sound / that saved a wretch like me",
        "I once was lost but now am found / was blind but now I see",
        "Twas grace that taught my heart to fear / and grace my fears relieved",
        "How precious did that grace appear / the hour I first believed",
    ];

    fn go(
        f: &mut Follower,
        live: &LiveView,
        heard: &str,
        next: Option<&NextVerse>,
        now: u64,
    ) -> Option<Step> {
        f.decide(live, heard, next, now).map(|d| d.step)
    }

    fn timed(blocks: &[&str], starts: &[u64]) -> Arc<PresentableContent> {
        let mut content = (*song(blocks)).clone();
        for (b, s) in content.blocks.iter_mut().zip(starts) {
            b.start_ms = Some(*s);
        }
        Arc::new(content)
    }

    #[test]
    fn finds_the_line_anywhere_in_the_song_when_turned_on_late() {
        let hymn = song(&HYMN);
        let mut f = on();
        // Live at the first block, but the singers are already in the last one.
        assert_eq!(
            go(
                &mut f,
                &live(&hymn, 0),
                "how precious did that grace appear",
                None,
                0
            ),
            Some(Step::To(3))
        );
        // Two or three loose words are not enough to jump.
        let mut f = on();
        assert_eq!(go(&mut f, &live(&hymn, 0), "the hour", None, 0), None);
    }

    #[test]
    fn a_repeated_chorus_is_found_at_its_next_occurrence() {
        let chorus = "My chains are gone / I've been set free";
        let content = song(&[
            "Verse one line / and another",
            chorus,
            "Verse two line / and one more",
            chorus,
            "Final tag line / to end",
        ]);
        let mut f = on();
        assert_eq!(
            go(
                &mut f,
                &live(&content, 2),
                "my chains are gone I've been",
                None,
                0
            ),
            Some(Step::To(3))
        );
    }

    #[test]
    fn estimates_where_a_timed_recording_is() {
        let hymn = timed(&HYMN, &[10_000, 20_000, 30_000, 40_000]);
        let mut f = on();
        // Heard the end of block 1: block 2 starts at 20 s; words heard 600 ms ago.
        let d = f
            .decide(&live(&hymn, 0), "that saved a wretch like me", None, 0)
            .unwrap();
        assert_eq!(d.step, Step::To(1));
        assert_eq!(d.position_ms(&hymn, 600), Some(20_600));
        // Found mid-block 4 ("did that grace", 5 of 11 words): about 40 s + 0.9 × 4 s × 5/11.
        let mut f = on();
        let d = f
            .decide(&live(&hymn, 0), "how precious did that grace", None, 0)
            .unwrap();
        assert_eq!(d.step, Step::To(3));
        let at = d.position_ms(&hymn, 0).unwrap();
        assert!((41_500..=41_800).contains(&at), "{at}");
        // Untimed songs have no position.
        assert_eq!(d.position_ms(&song(&HYMN), 0), None);
    }

    fn on() -> Follower {
        let mut f = Follower::default();
        f.set_enabled(true);
        f
    }

    #[test]
    fn moves_on_when_the_next_block_is_sung_and_stays_on_ordinary_noise() {
        let hymn = song(&HYMN);
        let mut f = on();
        assert_eq!(
            go(
                &mut f,
                &live(&hymn, 0),
                "amazing grace how sweet the sound",
                None,
                0
            ),
            None
        );
        assert_eq!(
            go(
                &mut f,
                &live(&hymn, 0),
                "thank you everyone please be seated",
                None,
                2_000
            ),
            None
        );
        assert_eq!(
            go(
                &mut f,
                &live(&hymn, 0),
                "like me I once was lost but now",
                None,
                4_000
            ),
            Some(Step::To(1))
        );
    }

    #[test]
    fn moves_as_the_closing_words_of_the_current_block_are_sung() {
        let hymn = song(&HYMN);
        let mut f = on();
        assert_eq!(
            go(
                &mut f,
                &live(&hymn, 1),
                "now am found was blind but now I see",
                None,
                0
            ),
            Some(Step::To(2))
        );
    }

    #[test]
    fn never_bounces_back_to_the_block_it_just_left() {
        let hymn = song(&HYMN);
        let mut f = on();
        let step = go(&mut f, &live(&hymn, 1), "was blind but now I see", None, 0);
        assert_eq!(step, Some(Step::To(2)));
        f.moved(1, false, 0);
        // The same words are still in the window a moment later.
        assert_eq!(
            go(
                &mut f,
                &live(&hymn, 2),
                "found was blind but now I see",
                None,
                1_500
            ),
            None
        );
    }

    #[test]
    fn goes_back_only_on_strong_evidence() {
        let hymn = song(&HYMN);
        let mut f = on();
        // The singers repeat the previous lines.
        assert_eq!(go(&mut f, &live(&hymn, 2), "once was lost", None, 0), None);
        assert_eq!(
            go(
                &mut f,
                &live(&hymn, 2),
                "I once was lost but now am",
                None,
                2_000
            ),
            Some(Step::To(1))
        );
    }

    #[test]
    fn waits_for_the_operator_and_respects_blank_lock_and_off() {
        let hymn = song(&HYMN);
        let words = "like me I once was lost but now";
        let mut f = on();
        f.operator_acted(10_000);
        assert_eq!(f.resumes_in_ms(11_000), Some(4_000));
        assert_eq!(go(&mut f, &live(&hymn, 0), words, None, 14_999), None);
        assert_eq!(
            go(&mut f, &live(&hymn, 0), words, None, 15_000),
            Some(Step::To(1))
        );

        let mut blank = live(&hymn, 0);
        blank.visible = false;
        assert_eq!(go(&mut f, &blank, words, None, 20_000), None);
        let mut locked = live(&hymn, 0);
        locked.locked = true;
        assert_eq!(go(&mut f, &locked, words, None, 20_000), None);
        f.set_enabled(false);
        assert_eq!(go(&mut f, &live(&hymn, 0), words, None, 20_000), None);
    }

    #[test]
    fn continues_to_the_next_verse_of_scripture() {
        let passage = Arc::new(PresentableContent {
            content_ref: ContentRef::Scripture {
                edition: "web".into(),
                book: "JHN".into(),
                chapter: 3,
                verse_start: 16,
                verse_end: 16,
            },
            kind: ContentKind::Scripture,
            title: "John 3:16".into(),
            subtitle: String::new(),
            blocks: vec![block(
                "For God so loved the world, that he gave his one and only Son, that whoever believes in him should not perish, but have eternal life.",
            )],
            notice: None,
        });
        let next = NextVerse::new(
            passage.content_ref.clone(),
            PresentableContent {
                content_ref: ContentRef::Scripture {
                    edition: "web".into(),
                    book: "JHN".into(),
                    chapter: 3,
                    verse_start: 17,
                    verse_end: 17,
                },
                kind: ContentKind::Scripture,
                title: "John 3:17".into(),
                subtitle: String::new(),
                blocks: vec![block(
                    "For God didn't send his Son into the world to judge the world, but that the world should be saved through him.",
                )],
                notice: None,
            },
        )
        .unwrap();
        let mut f = on();
        assert_eq!(
            go(
                &mut f,
                &live(&passage, 0),
                "should not perish but have eternal life",
                Some(&next),
                0
            ),
            Some(Step::Continue)
        );
        assert_eq!(
            go(
                &mut f,
                &live(&passage, 0),
                "for god didn't send his son into the world",
                Some(&next),
                5_000
            ),
            Some(Step::Continue)
        );
    }

    #[test]
    fn books_are_never_followed() {
        let mut book = (*song(&HYMN)).clone();
        book.kind = ContentKind::Book;
        assert!(!Follower::applies(&live(&Arc::new(book), 0)));
    }
}
