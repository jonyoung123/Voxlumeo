//! LRCLIB adapter (https://lrclib.net/docs), documented endpoints only:
//! `GET /api/search` (≤ 20 results) and `GET /api/get/{id}`.
//!
//! - Sends only a title and optional artist; never audio.
//! - Identifies the client with a User-Agent, as the API asks.
//! - Requests are sequential and spaced; `429 Retry-After` is honoured.
//! - Records are cached in memory for the session only (bounded).
//! - Lyrics found online still need the operator's confirmation that they
//!   may be displayed before they enter the library (rights are separate
//!   from availability).

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex as AsyncMutex;

use crate::content::lrc::{TimedLine, parse_lrc};
use crate::errors::{AppError, AppResult};

pub const BASE_URL: &str = "https://lrclib.net";
const MIN_SPACING: Duration = Duration::from_millis(350);
const MAX_BODY: usize = 4 * 1024 * 1024;
const CACHE: usize = 64;
const MAX_FIELD: usize = 200;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    id: i64,
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    album_name: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

fn present(text: &Option<String>) -> bool {
    text.as_deref().is_some_and(|t| !t.trim().is_empty())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackCandidate {
    pub id: i64,
    pub track_name: String,
    pub artist_name: String,
    pub album_name: Option<String>,
    pub duration_sec: Option<f64>,
    pub instrumental: bool,
    pub has_synced: bool,
    pub has_plain: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LyricsKind {
    Synced,
    Plain,
    Instrumental,
    Unavailable,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsDocument {
    pub id: i64,
    pub track_name: String,
    pub artist_name: String,
    pub album_name: Option<String>,
    pub duration_sec: Option<f64>,
    pub kind: LyricsKind,
    /// Plain text (blank lines between stanzas), when available.
    pub plain: Option<String>,
    /// Parsed timed lines, when synced lyrics are available.
    pub lines: Vec<TimedLine>,
    pub source: String,
}

impl Record {
    fn candidate(&self) -> TrackCandidate {
        TrackCandidate {
            id: self.id,
            track_name: self.track_name.clone(),
            artist_name: self.artist_name.clone(),
            album_name: self.album_name.clone().filter(|a| !a.is_empty()),
            duration_sec: self.duration,
            instrumental: self.instrumental,
            has_synced: present(&self.synced_lyrics),
            has_plain: present(&self.plain_lyrics),
        }
    }

    fn document(&self) -> LyricsDocument {
        let lines = self
            .synced_lyrics
            .as_deref()
            .map(|s| parse_lrc(s).lines)
            .unwrap_or_default();
        let kind = if self.instrumental {
            LyricsKind::Instrumental
        } else if !lines.is_empty() {
            LyricsKind::Synced
        } else if present(&self.plain_lyrics) {
            LyricsKind::Plain
        } else {
            LyricsKind::Unavailable
        };
        LyricsDocument {
            id: self.id,
            track_name: self.track_name.clone(),
            artist_name: self.artist_name.clone(),
            album_name: self.album_name.clone().filter(|a| !a.is_empty()),
            duration_sec: self.duration,
            kind,
            plain: self.plain_lyrics.clone().filter(|p| !p.trim().is_empty()),
            lines,
            source: "LRCLIB (lrclib.net)".into(),
        }
    }

    /// LRC text to import (synced) or plain text, with its file extension.
    pub fn import_text(&self) -> Option<(&'static str, String)> {
        if self.instrumental {
            return None;
        }
        if present(&self.synced_lyrics) {
            return self.synced_lyrics.clone().map(|s| ("lrc", s));
        }
        self.plain_lyrics
            .clone()
            .filter(|p| !p.trim().is_empty())
            .map(|p| ("txt", p))
    }
}

/// What to import into the library for an LRCLIB record.
pub struct ImportSource {
    pub extension: &'static str,
    pub text: String,
    pub title: String,
    pub artist: String,
}

pub struct LrclibClient {
    base: String,
    http: reqwest::Client,
    /// Serialises requests and spaces them out.
    gate: AsyncMutex<Option<Instant>>,
    blocked_until: Mutex<Option<Instant>>,
    cache: Mutex<VecDeque<Record>>,
}

fn clean(field: &str) -> String {
    field.trim().chars().take(MAX_FIELD).collect()
}

impl LrclibClient {
    pub fn new(base: &str) -> AppResult<Self> {
        let http = reqwest::Client::builder()
            .user_agent(concat!(
                "Voxlumeo v",
                env!("CARGO_PKG_VERSION"),
                " (local-first desktop app; lyrics lookup)"
            ))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(Self {
            base: base.trim_end_matches('/').to_owned(),
            http,
            gate: AsyncMutex::new(None),
            blocked_until: Mutex::new(None),
            cache: Mutex::new(VecDeque::new()),
        })
    }

    fn remember(&self, records: &[Record]) {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        for r in records {
            cache.retain(|c| c.id != r.id);
            cache.push_back(r.clone());
            while cache.len() > CACHE {
                cache.pop_front();
            }
        }
    }

    fn cached(&self, id: i64) -> Option<Record> {
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|r| r.id == id)
            .cloned()
    }

    /// Forget the session cache (e.g. when the operator turns lookups off).
    pub fn clear(&self) {
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    async fn get_json(&self, url: reqwest::Url) -> AppResult<Option<Vec<u8>>> {
        if let Some(until) = *self.blocked_until.lock().unwrap_or_else(|e| e.into_inner())
            && Instant::now() < until
        {
            return Err(AppError::Provider(
                "LRCLIB asked Voxlumeo to wait before searching again. Try again in a minute, or search your library",
            ));
        }
        let mut last = self.gate.lock().await;
        if let Some(at) = *last {
            let wait = MIN_SPACING.saturating_sub(at.elapsed());
            if !wait.is_zero() {
                tokio::time::sleep(wait).await;
            }
        }
        let response = self.http.get(url).send().await;
        *last = Some(Instant::now());
        drop(last);
        let response = response.map_err(|_| {
            AppError::Provider(
                "LRCLIB could not be reached. Check your connection or search your library",
            )
        })?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS
            || status == reqwest::StatusCode::SERVICE_UNAVAILABLE
        {
            let retry = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok())
                .unwrap_or(if status.as_u16() == 429 { 30 } else { 2 })
                .min(3600);
            *self.blocked_until.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(Instant::now() + Duration::from_secs(retry));
            return Err(AppError::Provider(
                "LRCLIB is busy right now. Try again shortly, or search your library",
            ));
        }
        if !status.is_success() {
            return Err(AppError::Provider(
                "LRCLIB returned an error. Try again later, or search your library",
            ));
        }
        let mut body = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk =
                chunk.map_err(|_| AppError::Provider("The LRCLIB response was interrupted"))?;
            if body.len() + chunk.len() > MAX_BODY {
                return Err(AppError::Provider(
                    "The LRCLIB response was unexpectedly large",
                ));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Some(body))
    }

    pub async fn search(
        &self,
        track: &str,
        artist: Option<&str>,
    ) -> AppResult<Vec<TrackCandidate>> {
        let track = clean(track);
        if track.is_empty() {
            return Err(AppError::InvalidInput("song title"));
        }
        let mut url = reqwest::Url::parse(&format!("{}/api/search", self.base))
            .map_err(|e| AppError::Internal(e.to_string()))?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("track_name", &track);
            if let Some(artist) = artist.map(clean).filter(|a| !a.is_empty()) {
                q.append_pair("artist_name", &artist);
            }
        }
        let Some(body) = self.get_json(url).await? else {
            return Ok(Vec::new());
        };
        let records: Vec<Record> = serde_json::from_slice(&body)
            .map_err(|_| AppError::Provider("LRCLIB sent a response Voxlumeo could not read"))?;
        let records: Vec<Record> = records.into_iter().take(20).collect();
        self.remember(&records);
        Ok(records.iter().map(Record::candidate).collect())
    }

    async fn record(&self, id: i64) -> AppResult<Record> {
        if id <= 0 {
            return Err(AppError::InvalidInput("lyrics id"));
        }
        if let Some(r) = self.cached(id) {
            return Ok(r);
        }
        let url = reqwest::Url::parse(&format!("{}/api/get/{id}", self.base))
            .map_err(|e| AppError::Internal(e.to_string()))?;
        let body = self
            .get_json(url)
            .await?
            .ok_or(AppError::NotFound("lyrics record"))?;
        let record: Record = serde_json::from_slice(&body)
            .map_err(|_| AppError::Provider("LRCLIB sent a response Voxlumeo could not read"))?;
        self.remember(std::slice::from_ref(&record));
        Ok(record)
    }

    pub async fn lyrics(&self, id: i64) -> AppResult<LyricsDocument> {
        Ok(self.record(id).await?.document())
    }

    pub async fn import_source(&self, id: i64) -> AppResult<ImportSource> {
        let record = self.record(id).await?;
        let (extension, text) = record.import_text().ok_or(AppError::Unsupported(
            "This track has no lyrics to add (it may be instrumental)",
        ))?;
        Ok(ImportSource {
            extension,
            text,
            title: record.track_name.clone(),
            artist: record.artist_name.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::get;

    const SEARCH: &str = r#"[
      {"id": 7, "name": "Test", "trackName": "Original Song", "artistName": "Fixture Band",
       "albumName": "Demo", "duration": 125.0, "instrumental": false,
       "plainLyrics": "first line\nsecond line\n\nthird line",
       "syncedLyrics": "[00:01.00] first line\n[00:02.50] second line\n[00:05.00]\n[00:06.00] third line"},
      {"id": 8, "trackName": "Interlude", "artistName": "Fixture Band", "albumName": "",
       "duration": 60, "instrumental": true, "plainLyrics": null, "syncedLyrics": null}
    ]"#;

    async fn server() -> String {
        let app = Router::new()
            .route("/api/search", get(|| async { ([("content-type", "application/json")], SEARCH) }))
            .route(
                "/api/get/{id}",
                get(|axum::extract::Path(id): axum::extract::Path<i64>| async move {
                    let mut headers = HeaderMap::new();
                    if id == 429 {
                        headers.insert("retry-after", "120".parse().unwrap());
                        return (StatusCode::TOO_MANY_REQUESTS, headers, String::from("{}"));
                    }
                    (
                        StatusCode::NOT_FOUND,
                        headers,
                        String::from(r#"{"message":"Failed to find specified track","name":"TrackNotFound","statusCode":404}"#),
                    )
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn searches_parses_and_serves_lyrics_from_the_session_cache() {
        let client = LrclibClient::new(&server().await).unwrap();
        let results = client
            .search("Original Song", Some("Fixture Band"))
            .await
            .unwrap();
        assert_eq!(results.len(), 2);
        assert!(results[0].has_synced && results[0].has_plain);
        assert!(results[1].instrumental && results[1].album_name.is_none());
        let doc = client.lyrics(7).await.unwrap();
        assert_eq!(doc.kind, LyricsKind::Synced);
        assert_eq!(doc.lines.len(), 4);
        assert_eq!(doc.lines[1].time_ms, 2_500);
        assert_eq!(
            client.lyrics(8).await.unwrap().kind,
            LyricsKind::Instrumental
        );
        let import = client.import_source(7).await.unwrap();
        assert_eq!(import.extension, "lrc");
        assert!(client.import_source(8).await.is_err());
    }

    #[tokio::test]
    async fn not_found_and_rate_limits_are_honest() {
        let client = LrclibClient::new(&server().await).unwrap();
        assert!(matches!(
            client.lyrics(404).await,
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            client.lyrics(429).await,
            Err(AppError::Provider(_))
        ));
        // Retry-After is honoured: no request is sent until it passes.
        let started = Instant::now();
        assert!(matches!(
            client.lyrics(404).await,
            Err(AppError::Provider(_))
        ));
        assert!(started.elapsed() < Duration::from_millis(100));
        assert!(client.search("  ", None).await.is_err());
    }

    #[tokio::test]
    async fn requests_are_spaced_out() {
        let client = LrclibClient::new(&server().await).unwrap();
        let started = Instant::now();
        for _ in 0..3 {
            client.search("Original Song", None).await.unwrap();
        }
        assert!(started.elapsed() >= MIN_SPACING * 2);
    }

    /// Real network check against lrclib.net (opt-in):
    /// `cargo test real_lrclib -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn real_lrclib() {
        let client = LrclibClient::new(BASE_URL).unwrap();
        let results = client.search("Amazing Grace", None).await.unwrap();
        eprintln!("{} results", results.len());
        assert!(!results.is_empty() && results.len() <= 20);
        let first = &results[0];
        let doc = client.lyrics(first.id).await.unwrap();
        eprintln!(
            "{} — {}: {:?}, {} timed lines",
            doc.track_name,
            doc.artist_name,
            doc.kind,
            doc.lines.len()
        );
    }
}
