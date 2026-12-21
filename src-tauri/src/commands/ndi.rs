//! NDI® output commands (operator window only). Starting or stopping NDI
//! never touches listening or the program. NDI® is a registered trademark
//! of Vizrt NDI AB.

use std::sync::Arc;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, Webview};
use tauri_plugin_opener::OpenerExt;

use super::presentation::Presentation;
use super::{blocking, ensure_main};
use crate::errors::{AppError, AppResult};
use crate::ndi::{EVENT_NDI_STATUS, NdiResolution, NdiService, NdiStatus, Notify, runtime};
use crate::presentation::MAIN_LABEL;

pub type Ndi<'a> = State<'a, Arc<NdiService>>;

/// Re-read the status and send it to the operator window (receiver changes).
pub fn status_notifier<R: Runtime>(app: &AppHandle<R>) -> Notify {
    let app = app.clone();
    Arc::new(move || {
        let status = app.state::<Arc<NdiService>>().status();
        let _ = app.emit_to(MAIN_LABEL, EVENT_NDI_STATUS, status);
    })
}

fn announce<R: Runtime>(app: &AppHandle<R>, status: &NdiStatus) {
    let _ = app.emit_to(MAIN_LABEL, EVENT_NDI_STATUS, status);
}

#[tauri::command]
pub async fn get_ndi_status<R: Runtime>(webview: Webview<R>, ndi: Ndi<'_>) -> AppResult<NdiStatus> {
    ensure_main(&webview)?;
    // The first call loads the runtime library: keep it off the IPC thread.
    let ndi = ndi.inner().clone();
    blocking(move || Ok(ndi.status())).await
}

#[tauri::command]
pub async fn start_ndi_output<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    ndi: Ndi<'_>,
    presentation: Presentation<'_>,
) -> AppResult<NdiStatus> {
    ensure_main(&webview)?;
    let (ndi, program, notify) = (
        ndi.inner().clone(),
        presentation.subscribe_overlay(),
        status_notifier(&app),
    );
    let result = blocking(move || ndi.enable(program, notify)).await;
    let status = app.state::<Arc<NdiService>>().status();
    announce(&app, &status);
    result
}

#[tauri::command]
pub async fn stop_ndi_output<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    ndi: Ndi<'_>,
) -> AppResult<NdiStatus> {
    ensure_main(&webview)?;
    let ndi = ndi.inner().clone();
    let status = blocking(move || Ok(ndi.disable())).await?;
    announce(&app, &status);
    Ok(status)
}

#[tauri::command]
pub async fn set_ndi_config<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    ndi: Ndi<'_>,
    presentation: Presentation<'_>,
    source_name: String,
    resolution: NdiResolution,
) -> AppResult<NdiStatus> {
    ensure_main(&webview)?;
    let (ndi, program, notify) = (
        ndi.inner().clone(),
        presentation.subscribe_overlay(),
        status_notifier(&app),
    );
    let status = blocking(move || ndi.configure(&source_name, resolution, program, notify)).await?;
    announce(&app, &status);
    Ok(status)
}

/// Fixed NDI pages (NDI's licence asks for a link to ndi.video wherever NDI
/// is offered; the runtime download is NDI's own redistributable link).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NdiPage {
    Home,
    Download,
    Tools,
}

#[tauri::command]
pub fn open_ndi_page<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    page: NdiPage,
) -> AppResult<()> {
    ensure_main(&webview)?;
    let url = match page {
        NdiPage::Home => "https://ndi.video",
        NdiPage::Download => runtime::DOWNLOAD_URL,
        NdiPage::Tools => "https://ndi.video/tools/",
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| AppError::Provider("The browser could not be opened"))
}
