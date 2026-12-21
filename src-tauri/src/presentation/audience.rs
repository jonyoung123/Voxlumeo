//! Optional projector output: a separate `audience` window that renders only
//! the approved program (`/audience` route). It has its own minimal
//! capability (snapshot + event listening only) and never takes focus from
//! the operator. Closing it never stops listening or changes the program.

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, Position, Runtime, WebviewUrl,
    WebviewWindowBuilder, WindowEvent, window::Color,
};

use super::{EVENT_DISPLAY_STATUS, MAIN_LABEL};
use crate::errors::{AppError, AppResult};

pub const AUDIENCE_LABEL: &str = "audience";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    /// Position in the current monitor list; re-read the list after changes.
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudienceStatus {
    pub open: bool,
    pub fullscreen: bool,
}

pub fn monitors<R: Runtime>(app: &AppHandle<R>) -> AppResult<Vec<MonitorInfo>> {
    let primary = app.primary_monitor().ok().flatten();
    let list = app
        .available_monitors()
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(list
        .iter()
        .enumerate()
        .map(|(i, m)| MonitorInfo {
            id: i.to_string(),
            name: m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("Display {}", i + 1)),
            width: m.size().width,
            height: m.size().height,
            primary: primary
                .as_ref()
                .is_some_and(|p| p.position() == m.position() && p.size() == m.size()),
        })
        .collect())
}

pub fn status<R: Runtime>(app: &AppHandle<R>) -> AudienceStatus {
    match app.get_webview_window(AUDIENCE_LABEL) {
        Some(window) => AudienceStatus {
            open: true,
            fullscreen: window.is_fullscreen().unwrap_or(false),
        },
        None => AudienceStatus {
            open: false,
            fullscreen: false,
        },
    }
}

fn emit_status<R: Runtime>(app: &AppHandle<R>, status: &AudienceStatus) {
    let _ = app.emit_to(MAIN_LABEL, EVENT_DISPLAY_STATUS, status);
}

pub fn open<R: Runtime>(
    app: &AppHandle<R>,
    monitor_id: Option<&str>,
    fullscreen: bool,
) -> AppResult<AudienceStatus> {
    let target = match monitor_id {
        Some(id) => {
            let index: usize = id.parse().map_err(|_| AppError::InvalidInput("display"))?;
            let list = app
                .available_monitors()
                .map_err(|e| AppError::Internal(e.to_string()))?;
            Some(
                list.into_iter()
                    .nth(index)
                    .ok_or(AppError::NotFound("display"))?,
            )
        }
        None => None,
    };

    let window = match app.get_webview_window(AUDIENCE_LABEL) {
        Some(window) => window,
        None => {
            let window =
                WebviewWindowBuilder::new(app, AUDIENCE_LABEL, WebviewUrl::App("audience".into()))
                    .title("Voxlumeo — Audience output")
                    .inner_size(1280.0, 720.0)
                    .focused(false)
                    .background_color(Color(20, 24, 43, 255))
                    .build()
                    .map_err(|e| AppError::Internal(e.to_string()))?;
            let handle = app.clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed) {
                    emit_status(
                        &handle,
                        &AudienceStatus {
                            open: false,
                            fullscreen: false,
                        },
                    );
                }
            });
            window
        }
    };

    if let Some(monitor) = target {
        // Leave fullscreen first so the move applies, then re-enter.
        let _ = window.set_fullscreen(false);
        let pos = monitor.position();
        window
            .set_position(Position::Physical(PhysicalPosition::new(
                pos.x + 40,
                pos.y + 40,
            )))
            .map_err(|e| AppError::Internal(e.to_string()))?;
    }
    window
        .set_fullscreen(fullscreen)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let current = AudienceStatus {
        open: true,
        fullscreen,
    };
    emit_status(app, &current);
    Ok(current)
}

/// Leave fullscreen (Esc in the projector window). Affects only the audience
/// window and never its content.
pub fn leave_fullscreen<R: Runtime>(app: &AppHandle<R>) -> AppResult<AudienceStatus> {
    if let Some(window) = app.get_webview_window(AUDIENCE_LABEL) {
        window
            .set_fullscreen(false)
            .map_err(|e| AppError::Internal(e.to_string()))?;
    }
    let current = status(app);
    emit_status(app, &current);
    Ok(current)
}

pub fn close<R: Runtime>(app: &AppHandle<R>) -> AppResult<AudienceStatus> {
    if let Some(window) = app.get_webview_window(AUDIENCE_LABEL) {
        window
            .close()
            .map_err(|e| AppError::Internal(e.to_string()))?;
    }
    let closed = AudienceStatus {
        open: false,
        fullscreen: false,
    };
    emit_status(app, &closed);
    Ok(closed)
}
