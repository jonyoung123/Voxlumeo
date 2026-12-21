//! Thin, validated IPC entry points. Commands delegate to services and return
//! `AppResult<T>`; they never expose raw filesystem paths or shell access.
//! Every command must be registered in `lib.rs` (`generate_handler!`), listed
//! in `build.rs` (generated permissions), granted in `permissions/*.toml` and
//! documented in docs/architecture/ipc-contracts.md.

pub mod app;
pub mod audio;
pub mod broadcast;
pub mod content;
pub mod follow;
pub mod ndi;
pub mod online_bible;
pub mod presentation;
pub mod providers;
pub mod recognition;

use tauri::{Runtime, Webview};

use crate::errors::{AppError, AppResult};
use crate::presentation::MAIN_LABEL;

/// Defence in depth behind capabilities: privileged commands only run for
/// the operator window, never for the projector (audience) window.
pub fn ensure_main<R: Runtime>(webview: &Webview<R>) -> AppResult<()> {
    if webview.label() == MAIN_LABEL {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// Run CPU-heavy work (index builds, parsing) off the IPC thread.
pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}
