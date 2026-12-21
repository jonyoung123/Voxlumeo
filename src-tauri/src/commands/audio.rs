//! Audio session commands (operator window only). Session changes are
//! serialised by the audio owner thread; these wrappers only validate and
//! move the blocking wait off the IPC thread.

use std::sync::Arc;

use tauri::{Runtime, State, Webview};

use super::{blocking, ensure_main};
use crate::audio::{AudioDevice, AudioService, AudioSnapshot, ListeningConfig, devices};
use crate::errors::{AppError, AppResult};

type Audio<'a> = State<'a, Arc<AudioService>>;

fn session(id: &str) -> AppResult<String> {
    if id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(id.to_owned())
    } else {
        Err(AppError::InvalidInput("session id"))
    }
}

#[tauri::command]
pub async fn get_audio_devices<R: Runtime>(webview: Webview<R>) -> AppResult<Vec<AudioDevice>> {
    ensure_main(&webview)?;
    blocking(devices::list).await
}

#[tauri::command]
pub fn get_audio_status<R: Runtime>(
    webview: Webview<R>,
    audio: Audio<'_>,
) -> AppResult<AudioSnapshot> {
    ensure_main(&webview)?;
    Ok(audio.snapshot())
}

#[tauri::command]
pub async fn start_listening<R: Runtime>(
    webview: Webview<R>,
    audio: Audio<'_>,
    config: ListeningConfig,
) -> AppResult<AudioSnapshot> {
    ensure_main(&webview)?;
    let audio = audio.inner().clone();
    blocking(move || audio.start(config)).await
}

#[tauri::command]
pub async fn pause_listening<R: Runtime>(
    webview: Webview<R>,
    audio: Audio<'_>,
    session_id: String,
) -> AppResult<AudioSnapshot> {
    ensure_main(&webview)?;
    let id = session(&session_id)?;
    let audio = audio.inner().clone();
    blocking(move || audio.pause(id)).await
}

#[tauri::command]
pub async fn resume_listening<R: Runtime>(
    webview: Webview<R>,
    audio: Audio<'_>,
    session_id: String,
) -> AppResult<AudioSnapshot> {
    ensure_main(&webview)?;
    let id = session(&session_id)?;
    let audio = audio.inner().clone();
    blocking(move || audio.resume(id)).await
}

#[tauri::command]
pub async fn stop_listening<R: Runtime>(
    webview: Webview<R>,
    audio: Audio<'_>,
    session_id: String,
) -> AppResult<AudioSnapshot> {
    ensure_main(&webview)?;
    let id = session(&session_id)?;
    let audio = audio.inner().clone();
    blocking(move || audio.stop(id)).await
}

#[tauri::command]
pub async fn switch_input_device<R: Runtime>(
    webview: Webview<R>,
    audio: Audio<'_>,
    session_id: String,
    device_id: Option<String>,
) -> AppResult<AudioSnapshot> {
    ensure_main(&webview)?;
    let id = session(&session_id)?;
    let audio = audio.inner().clone();
    blocking(move || audio.switch_device(id, device_id)).await
}

#[tauri::command]
pub async fn set_input_gain<R: Runtime>(
    webview: Webview<R>,
    audio: Audio<'_>,
    gain: f32,
) -> AppResult<AudioSnapshot> {
    ensure_main(&webview)?;
    let audio = audio.inner().clone();
    blocking(move || audio.set_gain(gain)).await
}
