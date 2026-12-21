//! Program/output commands. Only these (operator-initiated) commands can
//! change what the audience sees. Content-changing commands carry the
//! revision the operator was looking at.

use std::sync::Arc;

use tauri::{AppHandle, Manager, Runtime, State, Webview};

use super::content::Content;
use super::ensure_main;
use super::online_bible::{ApiBible, resolve_any};
use crate::errors::{AppError, AppResult};
use crate::presentation::audience::{self, AudienceStatus, MonitorInfo};
use crate::presentation::content::{ContentRef, PresentableContent};
use crate::presentation::follow::FollowService;
use crate::presentation::program::{
    Navigation, OutputStyle, OutputTarget, ProgramSnapshot, RenderPayload,
};
use crate::presentation::{PresentationState, publish};
use crate::providers::ProviderSettings;

pub type Presentation<'a> = State<'a, Arc<PresentationState>>;

fn changed<R: Runtime, T>(
    app: &AppHandle<R>,
    presentation: &PresentationState,
    change: impl FnOnce(&mut crate::presentation::program::ProgramState) -> AppResult<T>,
) -> AppResult<ProgramSnapshot> {
    let (_, update) = presentation.apply(change)?;
    publish(app, update);
    operator_acted(app);
    presentation.snapshot()
}

/// Every operator program command pauses follow mode for a few seconds.
fn operator_acted<R: Runtime>(app: &AppHandle<R>) {
    if let Some(follow) = app.try_state::<Arc<FollowService>>() {
        follow.operator_acted();
    }
}

/// Resolve a reference for the private preview. Changes nothing.
#[tauri::command]
pub async fn resolve_content<R: Runtime>(
    webview: Webview<R>,
    content: Content<'_>,
    settings: State<'_, Arc<ProviderSettings>>,
    api_bible: ApiBible<'_>,
    content_ref: ContentRef,
) -> AppResult<PresentableContent> {
    ensure_main(&webview)?;
    let (resolved, _) =
        resolve_any(content.inner().clone(), &settings, &api_bible, content_ref).await?;
    Ok(resolved)
}

#[tauri::command]
pub fn get_program_snapshot<R: Runtime>(
    webview: Webview<R>,
    presentation: Presentation<'_>,
) -> AppResult<ProgramSnapshot> {
    ensure_main(&webview)?;
    presentation.snapshot()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)] // Tauri injects each state separately.
pub async fn take_live<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    content: Content<'_>,
    settings: State<'_, Arc<ProviderSettings>>,
    api_bible: ApiBible<'_>,
    presentation: Presentation<'_>,
    content_ref: ContentRef,
    block_index: Option<usize>,
    expected_revision: u64,
) -> AppResult<ProgramSnapshot> {
    ensure_main(&webview)?;
    let (resolved, fums_token) =
        resolve_any(content.inner().clone(), &settings, &api_bible, content_ref).await?;
    let snapshot = changed(&app, &presentation, |p| {
        p.take(resolved, block_index.unwrap_or(0), expected_revision)
    })?;
    // Licensed online text went live: report the view (API.Bible FUMS).
    api_bible.report_view(fums_token.as_deref());
    Ok(snapshot)
}

/// Next/Previous within the live item. At the end of a live Scripture
/// passage they continue verse by verse through the same chapter, and stop
/// (no change) at its first and last verse.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // Tauri injects each state separately.
pub async fn navigate_program<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    content: Content<'_>,
    settings: State<'_, Arc<ProviderSettings>>,
    api_bible: ApiBible<'_>,
    presentation: Presentation<'_>,
    navigation: Navigation,
    expected_revision: u64,
    // Set by Follow timing's own moves, so they don't count as the operator
    // taking control (which would hold Follow along off).
    automatic: Option<bool>,
) -> AppResult<ProgramSnapshot> {
    ensure_main(&webview)?;
    let (moved, update) = presentation.apply(|p| p.navigate(navigation, expected_revision))?;
    publish(&app, update);
    if automatic != Some(true) {
        operator_acted(&app);
    }
    if moved {
        return presentation.snapshot();
    }
    let Some((from, next)) = presentation.read(|p| p.continuation(navigation))? else {
        return presentation.snapshot();
    };
    match resolve_any(content.inner().clone(), &settings, &api_bible, next).await {
        Ok((resolved, fums_token)) => {
            let backwards = navigation == Navigation::Previous;
            let snapshot = changed(&app, &presentation, |p| {
                p.continue_to(resolved, &from, backwards, expected_revision)
            })?;
            api_bible.report_view(fums_token.as_deref());
            Ok(snapshot)
        }
        // Past the chapter's last verse: nothing more to show.
        Err(AppError::NotFound(_)) => presentation.snapshot(),
        Err(err) => Err(err),
    }
}

#[tauri::command]
pub fn set_program_lock<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    presentation: Presentation<'_>,
    locked: bool,
) -> AppResult<ProgramSnapshot> {
    ensure_main(&webview)?;
    changed(&app, &presentation, |p| {
        p.set_locked(locked);
        Ok(())
    })
}

#[tauri::command]
pub fn blank_program<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    presentation: Presentation<'_>,
) -> AppResult<ProgramSnapshot> {
    ensure_main(&webview)?;
    changed(&app, &presentation, |p| {
        p.blank();
        Ok(())
    })
}

#[tauri::command]
pub fn restore_program<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    presentation: Presentation<'_>,
) -> AppResult<ProgramSnapshot> {
    ensure_main(&webview)?;
    changed(&app, &presentation, |p| p.restore())
}

#[tauri::command]
pub fn clear_program<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    presentation: Presentation<'_>,
    expected_revision: u64,
) -> AppResult<ProgramSnapshot> {
    ensure_main(&webview)?;
    changed(&app, &presentation, |p| p.clear(expected_revision))
}

#[tauri::command]
pub fn set_output_style<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    presentation: Presentation<'_>,
    target: OutputTarget,
    style: OutputStyle,
    expected_revision: u64,
) -> AppResult<ProgramSnapshot> {
    ensure_main(&webview)?;
    changed(&app, &presentation, |p| {
        p.set_style(target, style, expected_revision)
    })
}

/// The only program command the projector window may call: its own render
/// payload (approved text of the current block, or blank).
#[tauri::command]
pub fn get_audience_snapshot(presentation: Presentation<'_>) -> AppResult<RenderPayload> {
    presentation.render(OutputTarget::Projector)
}

/// Esc in the projector window: leave fullscreen. Only the audience window
/// may call this, and it can affect nothing but its own fullscreen state.
#[tauri::command]
pub fn leave_audience_fullscreen<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
) -> AppResult<AudienceStatus> {
    if webview.label() != audience::AUDIENCE_LABEL {
        return Err(AppError::Forbidden);
    }
    audience::leave_fullscreen(&app)
}

#[tauri::command]
pub fn get_display_monitors<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
) -> AppResult<Vec<MonitorInfo>> {
    ensure_main(&webview)?;
    audience::monitors(&app)
}

#[tauri::command]
pub fn get_audience_status<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
) -> AppResult<AudienceStatus> {
    ensure_main(&webview)?;
    Ok(audience::status(&app))
}

#[tauri::command]
pub fn open_audience_window<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    monitor_id: Option<String>,
    fullscreen: bool,
) -> AppResult<AudienceStatus> {
    ensure_main(&webview)?;
    audience::open(&app, monitor_id.as_deref(), fullscreen)
}

#[tauri::command]
pub fn close_audience_window<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
) -> AppResult<AudienceStatus> {
    ensure_main(&webview)?;
    audience::close(&app)
}
