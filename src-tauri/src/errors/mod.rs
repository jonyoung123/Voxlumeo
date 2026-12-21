//! Structured, user-safe errors returned across IPC.
//!
//! Every error serialises to `{ code, message, retryable }` (mirrored by
//! `src/core/errors/appError.ts`). Messages are safe to show to the operator:
//! they never include stack traces, file paths, tokens or transcript text.
//! Internal detail belongs in logs (and never sensitive content).

use serde::ser::{Serialize, SerializeStruct, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The request was malformed or out of bounds.
    #[error("invalid input: {0}")]
    InvalidInput(&'static str),
    /// The referenced item (edition, song, book, passage) does not exist.
    #[error("not found: {0}")]
    NotFound(&'static str),
    /// A file or request that is understood but not supported (e.g. DRM).
    #[error("unsupported: {0}")]
    Unsupported(&'static str),
    /// An upload or document over the documented size limits.
    #[error("too large: {0}")]
    TooLarge(&'static str),
    /// The caller acted on an outdated program revision; refresh and retry.
    #[error("stale revision")]
    StaleRevision,
    /// Output is locked: content cannot be replaced until it is unlocked.
    #[error("program locked")]
    ProgramLocked,
    /// The preferred overlay port is taken by another application.
    #[error("port {0} in use")]
    PortInUse(u16),
    /// The calling window may not use this command.
    #[error("forbidden")]
    Forbidden,
    /// The OS refused microphone access.
    #[error("microphone permission denied")]
    PermissionDenied,
    /// No usable audio input device is connected.
    #[error("no input device")]
    NoInputDevice,
    /// The chosen input device disappeared or could not be opened.
    #[error("device unavailable")]
    DeviceUnavailable,
    /// The caller referred to a listening session that is no longer current.
    #[error("stale session")]
    StaleSession,
    /// A requested operation needs something not installed yet (model, tool).
    #[error("missing: {0}")]
    Missing(&'static str),
    /// A network provider failed or is unreachable; manual alternatives remain.
    #[error("provider: {0}")]
    Provider(&'static str),
    /// An internal failure the operator cannot fix directly.
    #[error("internal error")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::InvalidInput(_) => "invalid_input",
            AppError::NotFound(_) => "not_found",
            AppError::Unsupported(_) => "unsupported",
            AppError::TooLarge(_) => "too_large",
            AppError::StaleRevision => "stale_revision",
            AppError::ProgramLocked => "program_locked",
            AppError::PortInUse(_) => "port_in_use",
            AppError::Forbidden => "forbidden",
            AppError::PermissionDenied => "permission_denied",
            AppError::NoInputDevice => "no_input_device",
            AppError::DeviceUnavailable => "device_unavailable",
            AppError::StaleSession => "stale_session",
            AppError::Missing(_) => "missing",
            AppError::Provider(_) => "provider_unavailable",
            AppError::Internal(_) => "internal",
        }
    }

    pub fn user_message(&self) -> String {
        match self {
            AppError::InvalidInput(reason) => format!("The request was not valid: {reason}."),
            AppError::NotFound(what) => format!("That {what} could not be found."),
            AppError::Unsupported(reason) | AppError::TooLarge(reason) => {
                let mut message = (*reason).to_owned();
                if !message.ends_with('.') {
                    message.push('.');
                }
                message
            }
            AppError::StaleRevision => {
                "The output changed in the meantime. Check what is live and try again.".to_owned()
            }
            AppError::ProgramLocked => {
                "Output is locked. Unlock it before replacing what is live.".to_owned()
            }
            AppError::PortInUse(port) => format!(
                "Port {port} is already used by another application. Choose another port or let Voxlumeo pick a free one."
            ),
            AppError::Forbidden => "This window cannot do that.".to_owned(),
            AppError::PermissionDenied => "Microphone access is off for Voxlumeo. Allow it in System Settings › Privacy & Security › Microphone, then try again.".to_owned(),
            AppError::NoInputDevice => "No microphone or audio input was found. Connect one and try again.".to_owned(),
            AppError::DeviceUnavailable => "That audio input is not available. It may have been unplugged. Choose another input.".to_owned(),
            AppError::StaleSession => "That listening session has already ended.".to_owned(),
            AppError::Missing(reason) | AppError::Provider(reason) => {
                let mut message = (*reason).to_owned();
                if !message.ends_with('.') {
                    message.push('.');
                }
                message
            }
            AppError::Internal(_) => {
                "Something went wrong in Voxlumeo. Please try again.".to_owned()
            }
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(
            self,
            AppError::Internal(_)
                | AppError::StaleRevision
                | AppError::DeviceUnavailable
                | AppError::Provider(_)
        )
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 3)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.user_message())?;
        state.serialize_field("retryable", &self.retryable())?;
        state.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        AppError::Internal(error.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(error: serde_json::Error) -> Self {
        AppError::Internal(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialises_to_safe_shape_without_internal_detail() {
        let err = AppError::Internal("/Users/someone/secret/path failed".into());
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(json["code"], "internal");
        assert_eq!(json["retryable"], true);
        let message = json["message"].as_str().unwrap();
        assert!(
            !message.contains("/Users"),
            "internal detail leaked: {message}"
        );
        assert_eq!(json.as_object().unwrap().len(), 3);
    }

    #[test]
    fn invalid_input_is_not_retryable() {
        let json = serde_json::to_value(AppError::InvalidInput("too long")).unwrap();
        assert_eq!(json["code"], "invalid_input");
        assert_eq!(json["retryable"], false);
    }
}
