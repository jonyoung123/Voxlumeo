//! Microphone authorisation status (macOS TCC). Opening the stream is what
//! triggers the system prompt; this only reports the current answer so the
//! UI can explain a refusal instead of showing a silent meter.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    Granted,
    NotDetermined,
    Denied,
    /// Not reported on this platform.
    Unknown,
}

#[cfg(target_os = "macos")]
pub fn microphone() -> Permission {
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
    // SAFETY: AVMediaTypeAudio is an immutable framework constant, and the
    // class method only reads the process's authorisation state.
    unsafe {
        let Some(media) = AVMediaTypeAudio else {
            return Permission::Unknown;
        };
        match AVCaptureDevice::authorizationStatusForMediaType(media) {
            AVAuthorizationStatus::Authorized => Permission::Granted,
            AVAuthorizationStatus::NotDetermined => Permission::NotDetermined,
            AVAuthorizationStatus::Denied | AVAuthorizationStatus::Restricted => Permission::Denied,
            _ => Permission::Unknown,
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn microphone() -> Permission {
    Permission::Unknown
}
