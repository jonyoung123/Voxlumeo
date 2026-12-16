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
    /// An internal failure the operator cannot fix directly.
    #[error("internal error")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::InvalidInput(_) => "invalid_input",
            AppError::Internal(_) => "internal",
        }
    }

    pub fn user_message(&self) -> String {
        match self {
            AppError::InvalidInput(reason) => format!("The request was not valid: {reason}."),
            AppError::Internal(_) => {
                "Something went wrong in Voxlumeo. Please try again.".to_owned()
            }
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(self, AppError::Internal(_))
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
