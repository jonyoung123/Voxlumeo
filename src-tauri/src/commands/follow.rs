//! Follow mode commands (operator window only).

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Runtime, State, Webview};

use super::ensure_main;
use crate::errors::AppResult;
use crate::presentation::follow::{
    EVENT_FOLLOW_MOVED, EVENT_FOLLOW_STATUS, FollowEmit, FollowEvent, FollowService, FollowStatus,
    Publish,
};
use crate::presentation::{MAIN_LABEL, publish};

pub type Follow<'a> = State<'a, Arc<FollowService>>;

pub fn status_emitter<R: Runtime>(handle: &AppHandle<R>) -> FollowEmit {
    let handle = handle.clone();
    Arc::new(move |event| {
        let _ = match event {
            FollowEvent::Status(status) => handle.emit_to(MAIN_LABEL, EVENT_FOLLOW_STATUS, status),
            FollowEvent::Moved(moved) => handle.emit_to(MAIN_LABEL, EVENT_FOLLOW_MOVED, moved),
        };
    })
}

/// Follow mode's moves reach every output the same way an operator's do.
pub fn program_publisher<R: Runtime>(handle: &AppHandle<R>) -> Publish {
    let handle = handle.clone();
    Arc::new(move |update| publish(&handle, update))
}

#[tauri::command]
pub fn get_follow_status<R: Runtime>(
    webview: Webview<R>,
    follow: Follow<'_>,
) -> AppResult<FollowStatus> {
    ensure_main(&webview)?;
    Ok(follow.status())
}

#[tauri::command]
pub fn set_follow_mode<R: Runtime>(
    webview: Webview<R>,
    follow: Follow<'_>,
    enabled: bool,
) -> AppResult<FollowStatus> {
    ensure_main(&webview)?;
    Ok(follow.set_enabled(enabled))
}
