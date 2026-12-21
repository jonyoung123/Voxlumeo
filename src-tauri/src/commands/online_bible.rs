//! API.Bible commands (operator window only). Consent and the key are
//! checked here, natively, before any request leaves the computer.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime, State, Webview};
use tauri_plugin_opener::OpenerExt;

use super::content::Content;
use super::{blocking, ensure_main};
use crate::content::ContentState;
use crate::errors::{AppError, AppResult};
use crate::presentation::content::{
    ContentRef, PresentableContent, apply_edits, resolve, scripture_content, validate_scripture,
};
use crate::providers::ProviderSettings;
use crate::providers::api_bible::{
    ApiBibleClient, ApiBibleStatus, HOME_URL, KEYS_URL, OnlineChapter, OnlineVersion,
    is_online_edition,
};

pub type ApiBible<'a> = State<'a, Arc<ApiBibleClient>>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineBibleSnapshot {
    pub enabled: bool,
    #[serde(flatten)]
    pub status: ApiBibleStatus,
}

fn snapshot(settings: &ProviderSettings, client: &ApiBibleClient) -> OnlineBibleSnapshot {
    OnlineBibleSnapshot {
        enabled: settings.get().online_bible,
        status: client.status(),
    }
}

fn require_consent(settings: &ProviderSettings) -> AppResult<()> {
    if settings.get().online_bible {
        Ok(())
    } else {
        Err(AppError::Unsupported(
            "Online Bible versions are off. Turn them on in Settings › Content first",
        ))
    }
}

#[tauri::command]
pub async fn get_online_bible_status<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    client: ApiBible<'_>,
) -> AppResult<OnlineBibleSnapshot> {
    ensure_main(&webview)?;
    let (settings, client) = (settings.inner().clone(), client.inner().clone());
    // The first status read touches the keychain: keep it off the IPC thread.
    blocking(move || Ok(snapshot(&settings, &client))).await
}

#[tauri::command]
pub async fn save_online_bible_key<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    client: ApiBible<'_>,
    key: String,
) -> AppResult<OnlineBibleSnapshot> {
    ensure_main(&webview)?;
    require_consent(&settings)?;
    client.save_key(&key).await?;
    Ok(snapshot(&settings, &client))
}

#[tauri::command]
pub async fn remove_online_bible_key<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    client: ApiBible<'_>,
) -> AppResult<OnlineBibleSnapshot> {
    ensure_main(&webview)?;
    let (settings, client) = (settings.inner().clone(), client.inner().clone());
    blocking(move || {
        client.remove_key()?;
        Ok(snapshot(&settings, &client))
    })
    .await
}

#[tauri::command]
pub async fn list_online_bible_versions<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    client: ApiBible<'_>,
    refresh: bool,
) -> AppResult<Vec<OnlineVersion>> {
    ensure_main(&webview)?;
    require_consent(&settings)?;
    client.versions(refresh).await
}

fn check_book(content: &ContentState, book: &str) -> AppResult<usize> {
    content
        .catalog()?
        .book_index(book)
        .ok_or(AppError::NotFound("book of the Bible"))
}

#[tauri::command]
pub async fn get_online_bible_chapter<R: Runtime>(
    webview: Webview<R>,
    settings: State<'_, Arc<ProviderSettings>>,
    client: ApiBible<'_>,
    content: Content<'_>,
    edition: String,
    book: String,
    chapter: u16,
) -> AppResult<OnlineChapter> {
    ensure_main(&webview)?;
    require_consent(&settings)?;
    check_book(&content, &book)?;
    client.chapter(&edition, &book, chapter).await
}

/// Destinations the app may open in the browser: fixed API.Bible pages only
/// (the free plan asks for a visible link to api.bible).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApiBiblePage {
    Home,
    Keys,
}

#[tauri::command]
pub fn open_api_bible_page<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    page: ApiBiblePage,
) -> AppResult<()> {
    ensure_main(&webview)?;
    let url = match page {
        ApiBiblePage::Home => HOME_URL,
        ApiBiblePage::Keys => KEYS_URL,
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| AppError::Provider("The browser could not be opened"))
}

/// Resolve any reference: local content natively, online Bible versions
/// through API.Bible (consent and key required). Returns the FUMS token of
/// online text so a take-live can report the view.
pub async fn resolve_any(
    content: Arc<ContentState>,
    settings: &ProviderSettings,
    client: &ApiBibleClient,
    reference: ContentRef,
) -> AppResult<(PresentableContent, Option<String>)> {
    if let ContentRef::Edited { base, .. } = &reference {
        let (resolved, fums) = resolve_one(content, settings, client, base.base().clone()).await?;
        return Ok((apply_edits(resolved, &reference)?, fums));
    }
    resolve_one(content, settings, client, reference).await
}

async fn resolve_one(
    content: Arc<ContentState>,
    settings: &ProviderSettings,
    client: &ApiBibleClient,
    reference: ContentRef,
) -> AppResult<(PresentableContent, Option<String>)> {
    let ContentRef::Scripture {
        edition,
        book,
        chapter,
        ..
    } = &reference
    else {
        return blocking(move || resolve(&content, &reference))
            .await
            .map(|c| (c, None));
    };
    if !is_online_edition(edition) {
        return blocking(move || resolve(&content, &reference))
            .await
            .map(|c| (c, None));
    }
    require_consent(settings)?;
    let (start, end) = validate_scripture(&reference)?;
    let book_index = check_book(&content, book)?;
    let book_name = content.catalog()?.books[book_index].name.clone();
    let fetched = client.chapter(edition, book, *chapter).await?;
    let version = match client.known_version(edition) {
        Some(v) => Some(v),
        None => client
            .versions(false)
            .await
            .ok()
            .and_then(|_| client.known_version(edition)),
    };
    let (abbreviation, name) = version
        .map(|v| (v.abbreviation, v.name))
        .unwrap_or_else(|| ("API.Bible".into(), "Online version (API.Bible)".into()));
    let verses: Vec<(u16, &str)> = fetched
        .verses
        .iter()
        .filter(|v| (start..=end).contains(&v.number))
        .map(|v| (v.number, v.text.as_str()))
        .collect();
    let notice = Some(if fetched.copyright.is_empty() {
        format!(
            "{name}: text from API.Bible (api.bible). Check your licence before public display."
        )
    } else {
        format!("{} Text from API.Bible (api.bible).", fetched.copyright)
    });
    let resolved = scripture_content(&reference, &book_name, &verses, &abbreviation, name, notice)?;
    Ok((resolved, fetched.fums_token))
}
