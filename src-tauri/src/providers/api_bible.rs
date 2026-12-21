//! API.Bible adapter (https://docs.api.bible), opt-in, display only.
//!
//! The owner approved this as an exception to "no API keys" (AGENTS.md §3)
//! on these terms (ADR-0009):
//! - Off by default; needs its own consent flag *and* the user's own key.
//!   API.Bible's terms forbid sharing a key, so none ships with the app.
//! - The key lives in the OS credential store (macOS Keychain), never in a
//!   settings file, log or error message.
//! - Only a Bible id and a chapter reference are sent. Never audio,
//!   transcripts or search text: recognition and search stay on the local
//!   editions, and only the text shown comes from API.Bible.
//! - Text is cached in memory for the session only (bounded); nothing is
//!   written to disk, which also satisfies API.Bible's 30-day freshness rule.
//! - API.Bible's Fair Use Management System (FUMS) asks apps to report each
//!   view of copyrighted text. Voxlumeo reports the response token when a
//!   chapter is first fetched for display and when a passage goes live,
//!   with a random device and session id generated per launch (no user id).
//!   The consent text says so before anything is sent.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use crate::errors::{AppError, AppResult};

pub const BASE_URL: &str = "https://rest.api.bible/v1";
pub const FUMS_URL: &str = "https://fums.api.bible/f3";
/// Edition ids for online versions: `ab-` + the API.Bible id (lower case).
pub const EDITION_PREFIX: &str = "ab-";
pub const HOME_URL: &str = "https://api.bible";
pub const KEYS_URL: &str = "https://api.bible/sign-up";

const MAX_BODY: usize = 6 * 1024 * 1024;
const CACHE_CHAPTERS: usize = 64;
const MAX_KEY: usize = 128;
const KEYCHAIN_SERVICE: &str = "com.voxlumeo.desktop.api-bible";
const KEYCHAIN_USER: &str = "api-key";

/// Where the key is kept. The Keychain in the app; memory in tests.
pub trait KeyStore: Send + Sync {
    fn load(&self) -> Option<String>;
    fn save(&self, key: &str) -> AppResult<()>;
    fn delete(&self) -> AppResult<()>;
}

/// macOS Keychain / Windows Credential Manager. On other platforms the
/// `keyring` crate falls back to an in-memory store: the key is then kept
/// only until the app quits (documented in ADR-0009).
pub struct SystemKeyStore;

impl SystemKeyStore {
    fn entry() -> AppResult<keyring::Entry> {
        keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_USER)
            .map_err(|_| AppError::Provider("The system keychain is not available"))
    }
}

impl KeyStore for SystemKeyStore {
    fn load(&self) -> Option<String> {
        Self::entry().ok()?.get_password().ok()
    }

    fn save(&self, key: &str) -> AppResult<()> {
        Self::entry()?
            .set_password(key)
            .map_err(|_| AppError::Provider("The key could not be saved in the system keychain"))
    }

    fn delete(&self) -> AppResult<()> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(AppError::Provider(
                "The key could not be removed from the system keychain",
            )),
        }
    }
}

#[derive(Default)]
pub struct MemoryKeyStore(Mutex<Option<String>>);

impl KeyStore for MemoryKeyStore {
    fn load(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn save(&self, key: &str) -> AppResult<()> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(key.to_owned());
        Ok(())
    }
    fn delete(&self) -> AppResult<()> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OnlineVersion {
    /// Voxlumeo edition id (`ab-…`), used in references and preferences.
    pub edition_id: String,
    pub abbreviation: String,
    pub name: String,
    pub description: String,
    pub language: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OnlineVerse {
    pub number: u16,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineChapter {
    pub edition_id: String,
    pub book: String,
    pub chapter: u16,
    pub verses: Vec<OnlineVerse>,
    /// The publisher's copyright line, as API.Bible supplies it.
    pub copyright: String,
    #[serde(skip)]
    pub fums_token: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiBibleStatus {
    pub key_saved: bool,
    /// Requests made to API.Bible since launch (the free plan allows
    /// 5,000 a month; Voxlumeo does not keep a monthly count on disk).
    pub calls_this_session: u32,
}

/// API.Bible sends `null` for text it doesn't have (for example a Bible
/// without a description); treat it the same as a missing field.
fn nullable<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Deserialize)]
struct ListResponse {
    #[serde(default, deserialize_with = "nullable")]
    data: Vec<BibleRecord>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BibleRecord {
    id: String,
    #[serde(default, deserialize_with = "nullable")]
    abbreviation: String,
    #[serde(default, deserialize_with = "nullable")]
    abbreviation_local: String,
    #[serde(default, deserialize_with = "nullable")]
    name: String,
    #[serde(default, deserialize_with = "nullable")]
    description: String,
    #[serde(default)]
    language: Option<Language>,
    #[serde(default, rename = "type")]
    kind: Option<String>,
}

#[derive(Deserialize)]
struct Language {
    #[serde(default, deserialize_with = "nullable")]
    name: String,
}

#[derive(Deserialize)]
struct ChapterResponse {
    data: ChapterData,
    #[serde(default)]
    meta: Option<Meta>,
}

#[derive(Deserialize)]
struct ChapterData {
    #[serde(default, deserialize_with = "nullable")]
    content: String,
    #[serde(default, deserialize_with = "nullable")]
    copyright: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    #[serde(default)]
    fums_token: Option<String>,
}

/// `ab-<id>` → the API.Bible id, if it is shaped like one.
pub fn bible_id(edition_id: &str) -> Option<&str> {
    let id = edition_id.strip_prefix(EDITION_PREFIX)?;
    let ok = !id.is_empty()
        && id.len() <= 40
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    ok.then_some(id)
}

pub fn is_online_edition(edition_id: &str) -> bool {
    edition_id.starts_with(EDITION_PREFIX)
}

fn edition_id_for(id: &str) -> Option<String> {
    let edition = format!("{EDITION_PREFIX}{}", id.to_ascii_lowercase());
    bible_id(&edition).is_some().then_some(edition)
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Split `content-type=text` chapter content ("[1] In the beginning … [2] …")
/// into verses. A combined verse ("[16-17]") is kept under its first number.
/// Text before the first marker (a heading) is dropped.
pub fn parse_text_chapter(content: &str) -> Vec<OnlineVerse> {
    let bytes = content.as_bytes();
    let mut markers: Vec<(usize, usize, u16)> = Vec::new(); // (start, end, number)
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let digits_end = j;
            if digits_end > i + 1 && j < bytes.len() && bytes[j] == b'-' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
            }
            if digits_end > i + 1
                && digits_end - i <= 4
                && j < bytes.len()
                && bytes[j] == b']'
                && let Ok(n) = content[i + 1..digits_end].parse::<u16>()
                && n > 0
            {
                markers.push((i, j + 1, n));
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    let mut verses: Vec<OnlineVerse> = Vec::new();
    for (k, &(_, end, number)) in markers.iter().enumerate() {
        let next = markers.get(k + 1).map_or(content.len(), |m| m.0);
        let text = collapse(&content[end..next]);
        if text.is_empty() {
            continue;
        }
        match verses.iter_mut().find(|v| v.number == number) {
            Some(v) => {
                v.text.push(' ');
                v.text.push_str(&text);
            }
            None => verses.push(OnlineVerse { number, text }),
        }
    }
    verses.sort_by_key(|v| v.number);
    verses
}

fn random_id() -> String {
    let mut bytes = [0u8; 16];
    let _ = getrandom::fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub struct ApiBibleClient {
    base: String,
    fums_url: String,
    http: reqwest::Client,
    keys: Box<dyn KeyStore>,
    /// `None` until first read from the key store.
    key: Mutex<Option<Option<String>>>,
    versions: Mutex<Option<Vec<OnlineVersion>>>,
    chapters: Mutex<VecDeque<OnlineChapter>>,
    calls: AtomicU32,
    device_id: String,
    session_id: String,
}

impl ApiBibleClient {
    pub fn new(base: &str, fums_url: &str, keys: Box<dyn KeyStore>) -> AppResult<Self> {
        let http = reqwest::Client::builder()
            .user_agent(concat!(
                "Voxlumeo v",
                env!("CARGO_PKG_VERSION"),
                " (local-first desktop app; Bible text)"
            ))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(Self {
            base: base.trim_end_matches('/').to_owned(),
            fums_url: fums_url.to_owned(),
            http,
            keys,
            key: Mutex::new(None),
            versions: Mutex::new(None),
            chapters: Mutex::new(VecDeque::new()),
            calls: AtomicU32::new(0),
            device_id: random_id(),
            session_id: random_id(),
        })
    }

    fn key(&self) -> Option<String> {
        let mut key = self.key.lock().unwrap_or_else(|e| e.into_inner());
        key.get_or_insert_with(|| self.keys.load()).clone()
    }

    pub fn status(&self) -> ApiBibleStatus {
        ApiBibleStatus {
            key_saved: self.key().is_some(),
            calls_this_session: self.calls.load(Ordering::Relaxed),
        }
    }

    /// Forget everything fetched (consent withdrawn or key removed).
    pub fn clear(&self) {
        *self.versions.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.chapters
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Check a key against API.Bible, then keep it in the key store.
    pub async fn save_key(&self, key: &str) -> AppResult<ApiBibleStatus> {
        let key = key.trim();
        if key.is_empty()
            || key.len() > MAX_KEY
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(AppError::InvalidInput("API.Bible key"));
        }
        let versions = self.fetch_versions(key).await?;
        self.keys.save(key)?;
        *self.key.lock().unwrap_or_else(|e| e.into_inner()) = Some(Some(key.to_owned()));
        self.clear();
        *self.versions.lock().unwrap_or_else(|e| e.into_inner()) = Some(versions);
        Ok(self.status())
    }

    pub fn remove_key(&self) -> AppResult<ApiBibleStatus> {
        self.keys.delete()?;
        *self.key.lock().unwrap_or_else(|e| e.into_inner()) = Some(None);
        self.clear();
        Ok(self.status())
    }

    fn require_key(&self) -> AppResult<String> {
        self.key().ok_or(AppError::Missing(
            "an API.Bible key. Add your own free key in Settings › Content",
        ))
    }

    async fn get(&self, key: &str, url: reqwest::Url) -> AppResult<Vec<u8>> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let response = self
            .http
            .get(url)
            .header("api-key", key)
            .send()
            .await
            .map_err(|_| {
                AppError::Provider(
                    "API.Bible could not be reached. Check your connection, or use a bundled edition",
                )
            })?;
        match response.status().as_u16() {
            200..=299 => {}
            401 => {
                return Err(AppError::Provider(
                    "API.Bible did not accept the key. Check it in Settings › Content",
                ));
            }
            403 => {
                return Err(AppError::Provider(
                    "Your API.Bible key does not have access to this version. Request it on api.bible, or choose another",
                ));
            }
            404 => return Err(AppError::NotFound("chapter in this version")),
            429 => {
                return Err(AppError::Provider(
                    "API.Bible's request limit was reached. Use a bundled edition for now",
                ));
            }
            _ => {
                return Err(AppError::Provider(
                    "API.Bible returned an error. Try again later, or use a bundled edition",
                ));
            }
        }
        let mut body = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk =
                chunk.map_err(|_| AppError::Provider("The API.Bible response was interrupted"))?;
            if body.len() + chunk.len() > MAX_BODY {
                return Err(AppError::Provider(
                    "The API.Bible response was unexpectedly large",
                ));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }

    async fn fetch_versions(&self, key: &str) -> AppResult<Vec<OnlineVersion>> {
        let mut url = reqwest::Url::parse(&format!("{}/bibles", self.base))
            .map_err(|e| AppError::Internal(e.to_string()))?;
        url.query_pairs_mut().append_pair("language", "eng");
        let body = self.get(key, url).await?;
        let list: ListResponse = serde_json::from_slice(&body).map_err(|e| {
            // serde's message names only a position and an expected type, never the key or any text.
            eprintln!("API.Bible version list could not be read: {e}");
            AppError::Provider("API.Bible sent a response Voxlumeo could not read")
        })?;
        let mut versions: Vec<OnlineVersion> = list
            .data
            .into_iter()
            .filter(|b| b.kind.as_deref().is_none_or(|k| k == "text"))
            .filter_map(|b| {
                let edition_id = edition_id_for(&b.id)?;
                let abbreviation = if b.abbreviation_local.is_empty() {
                    b.abbreviation
                } else {
                    b.abbreviation_local
                };
                Some(OnlineVersion {
                    edition_id,
                    abbreviation: collapse(&abbreviation).chars().take(16).collect(),
                    name: collapse(&b.name).chars().take(120).collect(),
                    description: collapse(&b.description).chars().take(200).collect(),
                    language: b.language.map(|l| l.name).unwrap_or_default(),
                })
            })
            .collect();
        versions.sort_by(|a, b| {
            a.abbreviation
                .cmp(&b.abbreviation)
                .then(a.name.cmp(&b.name))
        });
        versions.dedup_by(|a, b| a.edition_id == b.edition_id);
        Ok(versions)
    }

    /// The versions this key can use (English). Cached for the session.
    pub async fn versions(&self, refresh: bool) -> AppResult<Vec<OnlineVersion>> {
        if !refresh
            && let Some(v) = self
                .versions
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        {
            return Ok(v);
        }
        let key = self.require_key()?;
        let versions = self.fetch_versions(&key).await?;
        *self.versions.lock().unwrap_or_else(|e| e.into_inner()) = Some(versions.clone());
        Ok(versions)
    }

    /// The cached version record for an edition id, if the list was loaded.
    pub fn known_version(&self, edition_id: &str) -> Option<OnlineVersion> {
        self.versions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()?
            .iter()
            .find(|v| v.edition_id == edition_id)
            .cloned()
    }

    fn cached(&self, edition_id: &str, book: &str, chapter: u16) -> Option<OnlineChapter> {
        self.chapters
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|c| c.edition_id == edition_id && c.book == book && c.chapter == chapter)
            .cloned()
    }

    /// One chapter of an online version. `book` must already be a validated
    /// USFM code (the caller checks it against the bundled book list).
    pub async fn chapter(
        &self,
        edition_id: &str,
        book: &str,
        chapter: u16,
    ) -> AppResult<OnlineChapter> {
        let id = bible_id(edition_id).ok_or(AppError::InvalidInput("online Bible version"))?;
        if chapter == 0 || chapter > 150 || book.len() != 3 {
            return Err(AppError::InvalidInput("chapter"));
        }
        if let Some(hit) = self.cached(edition_id, book, chapter) {
            return Ok(hit);
        }
        let key = self.require_key()?;
        let mut url = reqwest::Url::parse(&format!(
            "{}/bibles/{id}/chapters/{book}.{chapter}",
            self.base
        ))
        .map_err(|e| AppError::Internal(e.to_string()))?;
        url.query_pairs_mut()
            .append_pair("content-type", "text")
            .append_pair("include-notes", "false")
            .append_pair("include-titles", "false")
            .append_pair("include-chapter-numbers", "false")
            .append_pair("include-verse-numbers", "true");
        let body = self.get(&key, url).await?;
        let response: ChapterResponse = serde_json::from_slice(&body).map_err(|e| {
            eprintln!("API.Bible chapter could not be read: {e}");
            AppError::Provider("API.Bible sent a response Voxlumeo could not read")
        })?;
        let verses = parse_text_chapter(&response.data.content);
        if verses.is_empty() {
            return Err(AppError::NotFound("chapter in this version"));
        }
        let fetched = OnlineChapter {
            edition_id: edition_id.to_owned(),
            book: book.to_owned(),
            chapter,
            verses,
            copyright: collapse(&response.data.copyright),
            fums_token: response.meta.and_then(|m| m.fums_token),
        };
        let mut cache = self.chapters.lock().unwrap_or_else(|e| e.into_inner());
        cache.push_back(fetched.clone());
        while cache.len() > CACHE_CHAPTERS {
            cache.pop_front();
        }
        drop(cache);
        self.report_view(fetched.fums_token.as_deref());
        Ok(fetched)
    }

    /// FUMS: report one view of copyrighted text (fire and forget; failures
    /// never affect the operator).
    pub fn report_view(&self, token: Option<&str>) {
        let Some(token) = token.filter(|t| !t.is_empty() && t.len() <= 4096) else {
            return;
        };
        let Ok(mut url) = reqwest::Url::parse(&self.fums_url) else {
            return;
        };
        url.query_pairs_mut()
            .append_pair("t", token)
            .append_pair("dId", &self.device_id)
            .append_pair("sId", &self.session_id);
        let http = self.http.clone();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let _ = http.get(url).send().await;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::{Path, Query};
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::get;
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn edition_ids_round_trip_and_reject_odd_input() {
        assert_eq!(
            edition_id_for("78a9f6124f344018-01").as_deref(),
            Some("ab-78a9f6124f344018-01")
        );
        assert_eq!(
            bible_id("ab-78a9f6124f344018-01"),
            Some("78a9f6124f344018-01")
        );
        assert_eq!(bible_id("web"), None);
        assert_eq!(bible_id("ab-../etc"), None);
        assert_eq!(bible_id("ab-"), None);
        assert!(edition_id_for("bad id/../x").is_none());
    }

    #[test]
    fn reads_bible_lists_and_chapters_with_null_fields() {
        let list: ListResponse = serde_json::from_str(
            r#"{"data":[{"id":"de4e12af7f28f599-02","dblId":"x","relatedDbl":null,"name":"King James (Authorised) Version",
            "nameLocal":"King James Version","abbreviation":"engKJV","abbreviationLocal":null,"description":null,
            "descriptionLocal":null,"language":{"id":"eng","name":"English","nameLocal":"English","script":"Latin",
            "scriptDirection":"LTR"},"countries":[],"type":"text","updatedAt":"2023-01-01T00:00:00.000Z","audioBibles":[]},
            {"id":"0123456789abcdef-01","name":null,"abbreviation":null,"language":null,"type":null}]}"#,
        )
        .expect("a list with nulls parses");
        assert_eq!(list.data.len(), 2);
        assert_eq!(list.data[0].abbreviation, "engKJV");
        assert!(list.data[0].abbreviation_local.is_empty() && list.data[0].description.is_empty());
        let chapter: ChapterResponse =
            serde_json::from_str(r#"{"data":{"id":"x","content":"[1] In the beginning","copyright":null},"meta":{"fumsToken":null}}"#)
                .expect("a chapter with nulls parses");
        assert!(chapter.data.copyright.is_empty());
        let empty: ListResponse = serde_json::from_str(r#"{"data":null}"#).expect("null data");
        assert!(empty.data.is_empty());
    }

    #[test]
    fn parses_text_chapters() {
        let content = "The Beginning\n     [1] In the beginning God created the heavens and the earth. \n     [2] Now the earth was formless [and empty].  [3-4] And God said, \"Let there be light.\"\n";
        let verses = parse_text_chapter(content);
        assert_eq!(verses.len(), 3);
        assert_eq!(verses[0].number, 1);
        assert_eq!(
            verses[0].text,
            "In the beginning God created the heavens and the earth."
        );
        assert_eq!(verses[1].text, "Now the earth was formless [and empty].");
        assert_eq!(verses[2].number, 3);
        assert!(parse_text_chapter("no markers here").is_empty());
    }

    struct Fake {
        calls: Arc<AtomicUsize>,
        fums: Arc<AtomicUsize>,
        base: String,
    }

    async fn fake() -> Fake {
        let calls = Arc::new(AtomicUsize::new(0));
        let fums = Arc::new(AtomicUsize::new(0));
        let (c1, c2, f) = (calls.clone(), calls.clone(), fums.clone());
        let ok = |h: &HeaderMap| h.get("api-key").is_some_and(|v| v == "good-key");
        let app = axum::Router::new()
            .route(
                "/v1/bibles",
                get(move |h: HeaderMap| async move {
                    c1.fetch_add(1, Ordering::SeqCst);
                    if !ok(&h) {
                        return (StatusCode::UNAUTHORIZED, String::new());
                    }
                    (
                        StatusCode::OK,
                        r#"{"data":[{"id":"de4e12af7f28f599-02","abbreviation":"engKJV","abbreviationLocal":"KJV","name":"King James (Authorised) Version","description":"Protestant","language":{"id":"eng","name":"English"},"type":"text"},{"id":"abc-audio","abbreviation":"A","name":"Audio","type":"audio"}]}"#.to_owned(),
                    )
                }),
            )
            .route(
                "/v1/bibles/{id}/chapters/{chapter}",
                get(move |h: HeaderMap, Path((id, chapter)): Path<(String, String)>| async move {
                    c2.fetch_add(1, Ordering::SeqCst);
                    if !ok(&h) {
                        return (StatusCode::UNAUTHORIZED, String::new());
                    }
                    if id != "de4e12af7f28f599-02" {
                        return (StatusCode::FORBIDDEN, String::new());
                    }
                    if chapter != "JHN.3" {
                        return (StatusCode::NOT_FOUND, String::new());
                    }
                    (
                        StatusCode::OK,
                        r#"{"data":{"id":"JHN.3","content":"     [16] For God so loved the world. [17] For God sent not his Son.","copyright":"PUBLIC DOMAIN except in the United Kingdom"},"meta":{"fumsToken":"tok123"}}"#.to_owned(),
                    )
                }),
            )
            .route(
                "/f3",
                get(move |Query(q): Query<HashMap<String, String>>| async move {
                    if q.get("t").is_some_and(|t| t == "tok123")
                        && q.contains_key("dId")
                        && q.contains_key("sId")
                        && !q.contains_key("uId")
                    {
                        f.fetch_add(1, Ordering::SeqCst);
                    }
                    StatusCode::OK
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Fake {
            calls,
            fums,
            base: format!("http://{addr}"),
        }
    }

    fn client(fake: &Fake) -> ApiBibleClient {
        ApiBibleClient::new(
            &format!("{}/v1", fake.base),
            &format!("{}/f3", fake.base),
            Box::<MemoryKeyStore>::default(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn needs_a_key_and_rejects_a_bad_one() {
        let fake = fake().await;
        let c = client(&fake);
        assert!(!c.status().key_saved);
        assert!(matches!(
            c.chapter("ab-de4e12af7f28f599-02", "JHN", 3).await,
            Err(AppError::Missing(_))
        ));
        assert!(matches!(
            c.save_key("wrong-key").await,
            Err(AppError::Provider(_))
        ));
        assert!(!c.status().key_saved, "a rejected key is not stored");
        assert!(matches!(
            c.save_key("bad key!").await,
            Err(AppError::InvalidInput(_))
        ));
    }

    #[tokio::test]
    async fn lists_versions_fetches_chapters_caches_and_reports_views() {
        let fake = fake().await;
        let c = client(&fake);
        let status = c.save_key("good-key").await.unwrap();
        assert!(status.key_saved);
        let versions = c.versions(false).await.unwrap();
        assert_eq!(versions.len(), 1, "audio Bibles are left out");
        assert_eq!(versions[0].edition_id, "ab-de4e12af7f28f599-02");
        assert_eq!(versions[0].abbreviation, "KJV");

        let chapter = c.chapter("ab-de4e12af7f28f599-02", "JHN", 3).await.unwrap();
        assert_eq!(chapter.verses[0].number, 16);
        assert_eq!(
            chapter.copyright,
            "PUBLIC DOMAIN except in the United Kingdom"
        );
        let before = fake.calls.load(Ordering::SeqCst);
        c.chapter("ab-de4e12af7f28f599-02", "JHN", 3).await.unwrap();
        assert_eq!(
            fake.calls.load(Ordering::SeqCst),
            before,
            "second read is cached"
        );

        // The FUMS report is sent in the background.
        for _ in 0..50 {
            if fake.fums.load(Ordering::SeqCst) > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(fake.fums.load(Ordering::SeqCst), 1);

        assert!(matches!(
            c.chapter("ab-0000000000000000-01", "JHN", 3).await,
            Err(AppError::Provider(_))
        ));
        assert!(matches!(
            c.chapter("ab-de4e12af7f28f599-02", "GEN", 1).await,
            Err(AppError::NotFound(_))
        ));

        let status = c.remove_key().unwrap();
        assert!(!status.key_saved);
        assert!(matches!(
            c.chapter("ab-de4e12af7f28f599-02", "JHN", 3).await,
            Err(AppError::Missing(_))
        ));
    }
}
