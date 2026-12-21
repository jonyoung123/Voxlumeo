//! Broadcast overlay service commands (operator window only).

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Runtime, State, Webview};

use super::ensure_main;
use super::presentation::Presentation;
use crate::broadcast::server::ClientsChanged;
use crate::broadcast::{BroadcastService, EVENT_BROADCAST_STATUS, OverlayStatus};
use crate::errors::AppResult;
use crate::presentation::MAIN_LABEL;

pub type Broadcast<'a> = State<'a, Arc<BroadcastService>>;

pub const EVENT_BROADCAST_CLIENTS: &str = "broadcast:clients";

/// Tell the operator window how many browser sources are connected.
pub fn clients_notifier<R: Runtime>(app: &AppHandle<R>) -> ClientsChanged {
    let app = app.clone();
    Arc::new(move |count| {
        let _ = app.emit_to(MAIN_LABEL, EVENT_BROADCAST_CLIENTS, count);
    })
}

fn announce<R: Runtime>(app: &AppHandle<R>, status: &OverlayStatus) {
    let _ = app.emit_to(MAIN_LABEL, EVENT_BROADCAST_STATUS, status);
}

#[tauri::command]
pub async fn start_overlay_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    broadcast: Broadcast<'_>,
    presentation: Presentation<'_>,
    any_port: Option<bool>,
) -> AppResult<OverlayStatus> {
    ensure_main(&webview)?;
    let status = broadcast
        .start(
            presentation.subscribe_overlay(),
            any_port.unwrap_or(false),
            clients_notifier(&app),
        )
        .await;
    announce(&app, &status);
    Ok(status)
}

#[tauri::command]
pub async fn stop_overlay_service<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    broadcast: Broadcast<'_>,
) -> AppResult<OverlayStatus> {
    ensure_main(&webview)?;
    let status = broadcast.stop().await;
    announce(&app, &status);
    Ok(status)
}

#[tauri::command]
pub async fn get_overlay_status<R: Runtime>(
    webview: Webview<R>,
    broadcast: Broadcast<'_>,
) -> AppResult<OverlayStatus> {
    ensure_main(&webview)?;
    Ok(broadcast.status().await)
}

#[tauri::command]
pub async fn rotate_overlay_token<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    broadcast: Broadcast<'_>,
    presentation: Presentation<'_>,
) -> AppResult<OverlayStatus> {
    ensure_main(&webview)?;
    let status = broadcast
        .rotate_token(presentation.subscribe_overlay(), clients_notifier(&app))
        .await?;
    announce(&app, &status);
    Ok(status)
}

#[tauri::command]
pub async fn set_overlay_port<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    broadcast: Broadcast<'_>,
    presentation: Presentation<'_>,
    port: u16,
) -> AppResult<OverlayStatus> {
    ensure_main(&webview)?;
    let status = broadcast
        .set_port(
            port,
            presentation.subscribe_overlay(),
            clients_notifier(&app),
        )
        .await?;
    announce(&app, &status);
    Ok(status)
}
