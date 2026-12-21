//! Online provider commands (operator window only). Consent is checked here,
//! natively, before any request leaves the computer.

use std::sync::Arc;

use serde::Serialize;
use tauri::{Runtime, State, Webview};

use super::content::Content;
use super::{blocking, ensure_main};
use crate::audio::{AudioService, SessionState};
use crate::content::Upload;
use crate::content::songs::SongSummary;
use crate::errors::{AppError, AppResult};
use crate::providers::api_bible::ApiBibleClient;
use crate::providers::lrclib::{LrclibClient, LyricsDocument, TrackCandidate};
use crate::providers::songrec::{CLIP_SECONDS, IdentifyOutcome, SongRec, SongRecStatus};
use crate::providers::{ProviderConsent, ProviderSettings};
use crate::recognition::RecognitionService;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvidersSnapshot {
    pub consent: ProviderConsent,
    pub songrec: SongRecStatus,
}

fn snapshot(settings: &ProviderSettings) -> ProvidersSnapshot {
    ProvidersSnapshot {
        consent: settings.get(),
        songrec: SongRec::status(),
    }
}

#[tauri::command]
pub async fn get_providers<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
) -> AppResult<ProvidersSnapshot> {
    ensure_main(&webview)?;
    let settings = settings.inner().clone();
    blocking(move || Ok(snapshot(&settings))).await
}

#[tauri::command]
pub async fn set_provider_consent<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    lrclib: State<'_, Arc<LrclibClient>>,
    api_bible: State<'_, Arc<ApiBibleClient>>,
    consent: ProviderConsent,
) -> AppResult<ProvidersSnapshot> {
    ensure_main(&webview)?;
    if !consent.lyrics_online {
        lrclib.clear();
    }
    if !consent.online_bible {
        api_bible.clear();
    }
    let settings = settings.inner().clone();
    blocking(move || {
        settings.set(consent);
        Ok(snapshot(&settings))
    })
    .await
}

fn require_lyrics(settings: &ProviderSettings) -> AppResult<()> {
    if settings.get().lyrics_online {
        Ok(())
    } else {
        Err(AppError::Unsupported(
            "Online lyrics lookup is off. Turn it on first (only the title and artist are sent)",
        ))
    }
}

#[tauri::command]
pub async fn search_lyrics_online<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    lrclib: State<'_, Arc<LrclibClient>>,
    track_name: String,
    artist_name: Option<String>,
) -> AppResult<Vec<TrackCandidate>> {
    ensure_main(&webview)?;
    require_lyrics(&settings)?;
    lrclib.search(&track_name, artist_name.as_deref()).await
}

#[tauri::command]
pub async fn get_online_lyrics<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    lrclib: State<'_, Arc<LrclibClient>>,
    id: i64,
) -> AppResult<LyricsDocument> {
    ensure_main(&webview)?;
    require_lyrics(&settings)?;
    lrclib.lyrics(id).await
}

/// Add LRCLIB lyrics to the local library. The operator must confirm they
/// may use and display them; availability online is not a licence.
#[tauri::command]
pub async fn import_online_lyrics<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    lrclib: State<'_, Arc<LrclibClient>>,
    content: Content<'_>,
    id: i64,
    rights_confirmed: bool,
) -> AppResult<SongSummary> {
    ensure_main(&webview)?;
    require_lyrics(&settings)?;
    if !rights_confirmed {
        return Err(AppError::InvalidInput(
            "confirm that you have the right to use and display these lyrics",
        ));
    }
    let source = lrclib.import_source(id).await?;
    let content = content.inner().clone();
    blocking(move || {
        content.import_song(Upload {
            file_name: format!("lrclib.{}", source.extension),
            bytes: source.text.into_bytes(),
            title: Some(source.title),
            author: Some(source.artist).filter(|a| !a.is_empty()),
            rights_confirmed: true,
        })
    })
    .await
}

#[tauri::command]
pub async fn identify_recording<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    songrec: State<'_, Arc<SongRec>>,
    audio: State<'_, Arc<AudioService>>,
    recognition: State<'_, Arc<RecognitionService>>,
) -> AppResult<IdentifyOutcome> {
    ensure_main(&webview)?;
    if !settings.get().music_fingerprint {
        return Err(AppError::Unsupported(
            "Online music identification is off. Turn it on first (a short audio fingerprint is sent)",
        ));
    }
    if audio.snapshot().state != SessionState::Listening {
        return Err(AppError::Unsupported(
            "Start listening first: identification uses the audio Voxlumeo is already hearing",
        ));
    }
    let clip = {
        let shared = audio.shared();
        let ring = shared.ring.lock().unwrap_or_else(|e| e.into_inner());
        let end = ring.end();
        ring.slice(end.saturating_sub(16_000 * CLIP_SECONDS), end)
    }
    .unwrap_or_default();
    let Some(recording) = songrec.identify(clip).await? else {
        return Ok(IdentifyOutcome::NoMatch);
    };
    let library_song_id = recognition.propose_recording(&recording);
    Ok(IdentifyOutcome::Match {
        recording,
        library_song_id,
    })
}

/// Pages the Music screen can open in the user's browser. Opening one is an
/// explicit click; Voxlumeo itself sends nothing and reads nothing back.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LyricsPage {
    /// A web search for "<title> <artist> lyrics", so the operator can find
    /// the words and paste them in (after confirming their rights).
    #[serde(rename_all = "camelCase")]
    WebSearch {
        title: String,
        artist: Option<String>,
    },
    /// CCLI SongSelect, for churches with a CCLI licence.
    SongSelect,
}

pub const SONGSELECT_URL: &str = "https://songselect.ccli.com/";
const WEB_SEARCH_URL: &str = "https://www.google.com/search";

fn search_term(value: &str, field: &'static str) -> AppResult<String> {
    let value = value.trim();
    if value.chars().count() > 200 || value.chars().any(char::is_control) {
        return Err(AppError::InvalidInput(field));
    }
    Ok(value.to_owned())
}

pub fn lyrics_page_url(page: &LyricsPage) -> AppResult<String> {
    match page {
        LyricsPage::SongSelect => Ok(SONGSELECT_URL.to_owned()),
        LyricsPage::WebSearch { title, artist } => {
            let title = search_term(title, "song title")?;
            if title.is_empty() {
                return Err(AppError::InvalidInput("song title"));
            }
            let artist = search_term(artist.as_deref().unwrap_or(""), "artist")?;
            let query = [title.as_str(), artist.as_str(), "lyrics"]
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            reqwest::Url::parse_with_params(WEB_SEARCH_URL, [("q", query)])
                .map(String::from)
                .map_err(|_| AppError::InvalidInput("song title"))
        }
    }
}

#[tauri::command]
pub fn open_lyrics_page<R: Runtime>(
    app: tauri::AppHandle<R>,
    webview: Webview<R>,
    page: LyricsPage,
) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    ensure_main(&webview)?;
    let url = lyrics_page_url(&page)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| AppError::Provider("The browser could not be opened"))
}

#[cfg(test)]
mod lyrics_page_tests {
    use super::*;

    #[test]
    fn builds_an_encoded_search_and_a_fixed_songselect_link() {
        let url = lyrics_page_url(&LyricsPage::WebSearch {
            title: " Ọmọ & Grace ".into(),
            artist: Some("Choir #1".into()),
        })
        .unwrap();
        assert!(url.starts_with("https://www.google.com/search?q="));
        assert!(url.contains("Choir+%231+lyrics"));
        assert!(url.contains("%26"), "ampersand is encoded: {url}");
        assert_eq!(
            lyrics_page_url(&LyricsPage::SongSelect).unwrap(),
            SONGSELECT_URL
        );
    }

    #[test]
    fn rejects_empty_long_or_control_input() {
        let page = |title: &str| LyricsPage::WebSearch {
            title: title.into(),
            artist: None,
        };
        assert!(lyrics_page_url(&page("  ")).is_err());
        assert!(lyrics_page_url(&page(&"x".repeat(201))).is_err());
        assert!(lyrics_page_url(&page("a\nb")).is_err());
    }
}
