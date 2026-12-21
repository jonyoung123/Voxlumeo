//! Recognition and speech-model commands (operator window only). Results
//! are session-only; nothing here reads or writes history.

use std::sync::Arc;

use tauri::{Runtime, State, Webview};

use super::{blocking, ensure_main};
use crate::errors::{AppError, AppResult};
use crate::recognition::candidates::CandidateStatus;
use crate::recognition::matcher::Focus;
use crate::recognition::speech_models::ModelInfo;
use crate::recognition::{
    RecognitionService, RecognitionSnapshot, RecognitionStatus, SuggestionsSnapshot,
};

type Recognition<'a> = State<'a, Arc<RecognitionService>>;

fn candidate_id(id: &str) -> AppResult<&str> {
    let ok = id.len() <= 17
        && id.starts_with('c')
        && id.len() > 1
        && id[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok {
        Ok(id)
    } else {
        Err(AppError::InvalidInput("suggestion id"))
    }
}

fn model_id(id: &str) -> AppResult<&str> {
    if id.len() <= 32
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        Ok(id)
    } else {
        Err(AppError::InvalidInput("model id"))
    }
}

#[tauri::command]
pub fn get_recognition_snapshot<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
) -> AppResult<RecognitionSnapshot> {
    ensure_main(&webview)?;
    Ok(recognition.snapshot())
}

#[tauri::command]
pub fn set_recognition_focus<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
    focus: Focus,
) -> AppResult<RecognitionStatus> {
    ensure_main(&webview)?;
    recognition.set_focus(focus)
}

#[tauri::command]
pub async fn set_recognition_edition<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
    edition: String,
) -> AppResult<RecognitionStatus> {
    ensure_main(&webview)?;
    if edition.len() > 16 {
        return Err(AppError::InvalidInput("edition"));
    }
    let service = recognition.inner().clone();
    blocking(move || service.set_edition(&edition)).await
}

#[tauri::command]
pub fn set_suggestions_paused<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
    paused: bool,
) -> AppResult<RecognitionStatus> {
    ensure_main(&webview)?;
    Ok(recognition.set_suggestions_paused(paused))
}

#[tauri::command]
pub fn dismiss_candidate<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
    candidate_id: String,
) -> AppResult<SuggestionsSnapshot> {
    ensure_main(&webview)?;
    recognition.dismiss(self::candidate_id(&candidate_id)?)
}

/// "Wrong song": forget the identified recording (and its cards) and
/// identify again from the next stretch of music.
#[tauri::command]
pub fn reject_identified_song<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
) -> AppResult<RecognitionStatus> {
    ensure_main(&webview)?;
    recognition.reject_identified()
}

#[tauri::command]
pub fn snooze_candidate<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
    candidate_id: String,
) -> AppResult<SuggestionsSnapshot> {
    ensure_main(&webview)?;
    recognition.snooze(self::candidate_id(&candidate_id)?)
}

#[tauri::command]
pub fn mark_candidate<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
    candidate_id: String,
    status: CandidateStatus,
) -> AppResult<SuggestionsSnapshot> {
    ensure_main(&webview)?;
    recognition.mark(self::candidate_id(&candidate_id)?, status)
}

#[tauri::command]
pub fn get_speech_models<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
) -> AppResult<Vec<ModelInfo>> {
    ensure_main(&webview)?;
    Ok(recognition.models().list())
}

#[tauri::command]
pub fn install_speech_model<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
    model_id: String,
) -> AppResult<ModelInfo> {
    ensure_main(&webview)?;
    recognition.models().install(self::model_id(&model_id)?)
}

#[tauri::command]
pub fn cancel_speech_model_install<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
    model_id: String,
) -> AppResult<()> {
    ensure_main(&webview)?;
    recognition.models().cancel(self::model_id(&model_id)?)
}

#[tauri::command]
pub async fn remove_speech_model<R: Runtime>(
    webview: Webview<R>,
    recognition: Recognition<'_>,
    model_id: String,
) -> AppResult<Vec<ModelInfo>> {
    ensure_main(&webview)?;
    let id = self::model_id(&model_id)?.to_owned();
    let service = recognition.inner().clone();
    blocking(move || service.models().remove(&id)).await
}
