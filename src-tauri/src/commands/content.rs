//! Content commands: Scripture/song/book search, library listing and
//! authorised imports. Imports receive the file's bytes as the raw request
//! body (from a user-selected file), never a filesystem path.

use std::sync::Arc;

use tauri::ipc::{InvokeBody, Request};
use tauri::{Runtime, State, Webview};

use super::{blocking, ensure_main};
use crate::content::bible::ScriptureSearchResponse;
use crate::content::books::{BookChapterView, BookHit, BookMeta};
use crate::content::epub::percent_decode;
use crate::content::songs::{Song, SongHit, SongSummary};
use crate::content::{ContentState, LibraryUsage, Upload};
use crate::errors::{AppError, AppResult};

pub type Content<'a> = State<'a, Arc<ContentState>>;

const MAX_QUERY_CHARS: usize = 1_000;

fn check_query(query: &str) -> AppResult<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidInput("enter something to search for"));
    }
    if trimmed.chars().count() > MAX_QUERY_CHARS {
        return Err(AppError::InvalidInput("search text is too long"));
    }
    Ok(trimmed.to_owned())
}

fn check_id(id: &str) -> AppResult<String> {
    if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(AppError::InvalidInput("unknown item"));
    }
    Ok(id.to_owned())
}

#[tauri::command]
pub async fn search_scripture<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    query: String,
    edition: String,
    limit: Option<u8>,
) -> AppResult<ScriptureSearchResponse> {
    ensure_main(&webview)?;
    let query = check_query(&query)?;
    let edition = check_id(&edition)?;
    let limit = usize::from(limit.unwrap_or(8).clamp(1, 25));
    let content = content.inner().clone();
    blocking(move || {
        let catalog = content.catalog()?;
        let bible = content.edition(&edition)?;
        Ok(bible.search(&catalog, &query, limit))
    })
    .await
}

#[tauri::command]
pub async fn list_songs<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
) -> AppResult<Vec<SongSummary>> {
    ensure_main(&webview)?;
    let content = content.inner().clone();
    blocking(move || Ok(content.songs()?.summaries())).await
}

#[tauri::command]
pub async fn get_song<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    id: String,
) -> AppResult<Song> {
    ensure_main(&webview)?;
    let id = check_id(&id)?;
    let content = content.inner().clone();
    blocking(move || {
        content
            .songs()?
            .get(&id)
            .cloned()
            .ok_or(AppError::NotFound("song"))
    })
    .await
}

#[tauri::command]
pub async fn search_songs<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    query: String,
) -> AppResult<Vec<SongHit>> {
    ensure_main(&webview)?;
    let query = check_query(&query)?;
    let content = content.inner().clone();
    blocking(move || Ok(content.songs()?.search(&query, 12))).await
}

fn header(request: &Request<'_>, name: &str) -> Option<String> {
    request
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .and_then(percent_decode)
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn upload_from(request: &Request<'_>) -> AppResult<Upload> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::InvalidInput("expected file contents"));
    };
    let file_name = header(request, "x-voxlumeo-file-name")
        .ok_or(AppError::InvalidInput("missing file name"))?;
    Ok(Upload {
        file_name,
        bytes: bytes.clone(),
        title: header(request, "x-voxlumeo-title"),
        author: header(request, "x-voxlumeo-author"),
        rights_confirmed: header(request, "x-voxlumeo-rights-confirmed").as_deref() == Some("true"),
    })
}

#[tauri::command]
pub async fn import_song<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    request: Request<'_>,
) -> AppResult<SongSummary> {
    ensure_main(&webview)?;
    let upload = upload_from(&request)?;
    let content = content.inner().clone();
    blocking(move || content.import_song(upload)).await
}

#[tauri::command]
pub async fn remove_song<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    let content = content.inner().clone();
    blocking(move || content.remove_song(&id)).await
}

#[tauri::command]
pub async fn list_books<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
) -> AppResult<Vec<BookMeta>> {
    ensure_main(&webview)?;
    let content = content.inner().clone();
    blocking(move || Ok(content.books()?.metas())).await
}

#[tauri::command]
pub async fn get_book_chapter<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    id: String,
    chapter: u32,
) -> AppResult<BookChapterView> {
    ensure_main(&webview)?;
    let id = check_id(&id)?;
    let content = content.inner().clone();
    blocking(move || content.books()?.chapter_view(&id, chapter as usize)).await
}

#[tauri::command]
pub async fn search_book_passages<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    query: String,
    book_id: Option<String>,
) -> AppResult<Vec<BookHit>> {
    ensure_main(&webview)?;
    let query = check_query(&query)?;
    let book_id = book_id.map(|id| check_id(&id)).transpose()?;
    let content = content.inner().clone();
    blocking(move || Ok(content.books()?.search(&query, book_id.as_deref(), 12))).await
}

#[tauri::command]
pub async fn import_book<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    request: Request<'_>,
) -> AppResult<BookMeta> {
    ensure_main(&webview)?;
    let upload = upload_from(&request)?;
    let content = content.inner().clone();
    blocking(move || content.import_book(upload)).await
}

#[tauri::command]
pub async fn remove_book<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    let content = content.inner().clone();
    blocking(move || content.remove_book(&id)).await
}

#[tauri::command]
pub async fn get_library_usage<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
) -> AppResult<LibraryUsage> {
    ensure_main(&webview)?;
    let content = content.inner().clone();
    blocking(move || Ok(content.usage())).await
}
