//! Online providers (Phase 6). Every one is off until the operator opts in;
//! the consent flags are enforced here, natively, not only in the UI.
//!
//! - `lrclib`  — lyrics metadata search and retrieval (title/artist only;
//!   never audio).
//! - `songrec` — experimental recorded-music fingerprinting through a
//!   SongRec binary the user installed themselves.
//! - `api_bible` — copyrighted Bible versions shown from API.Bible with the
//!   user's own key (display only; ADR-0009).
//!
//! Only the consent flags are stored (`providers.json`); no queries,
//! results or audio are ever written to disk.

pub mod api_bible;
pub mod lrclib;
pub mod songrec;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::recognition::{IdentifyFuture, RecordingIdentifier};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderConsent {
    /// Send song titles/artists to LRCLIB to look up lyrics.
    pub lyrics_online: bool,
    /// Send audio fingerprints of short clips to an online recognition
    /// service through SongRec, when the operator asks.
    pub music_fingerprint: bool,
    /// Also identify automatically when sustained music is heard (Phase 7).
    /// Has no effect without `music_fingerprint`.
    pub auto_identify: bool,
    /// Fetch Bible text from API.Bible (with the user's own key) to show
    /// versions that cannot be bundled. Sends a version id and chapter
    /// reference, plus API.Bible's required usage report.
    pub online_bible: bool,
}

/// The recognition engine's view of SongRec: automatic identification
/// only with both consents and the tool installed.
pub struct AutoIdentifier {
    pub settings: Arc<ProviderSettings>,
    pub songrec: Arc<songrec::SongRec>,
}

impl RecordingIdentifier for AutoIdentifier {
    fn auto_enabled(&self) -> bool {
        let consent = self.settings.get();
        consent.music_fingerprint && consent.auto_identify && songrec::SongRec::status().installed
    }

    fn identify(&self, samples: Vec<f32>) -> IdentifyFuture {
        let songrec = self.songrec.clone();
        let settings = self.settings.clone();
        Box::pin(async move {
            // Consent can be withdrawn between the trigger and the request.
            let consent = settings.get();
            if !(consent.music_fingerprint && consent.auto_identify) {
                return Ok(None);
            }
            songrec.identify(samples).await
        })
    }
}

pub struct ProviderSettings {
    path: Option<PathBuf>,
    consent: Mutex<ProviderConsent>,
}

impl ProviderSettings {
    pub fn new(path: Option<PathBuf>) -> Self {
        let consent = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            consent: Mutex::new(consent),
        }
    }

    pub fn get(&self) -> ProviderConsent {
        *self.consent.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set(&self, consent: ProviderConsent) -> ProviderConsent {
        *self.consent.lock().unwrap_or_else(|e| e.into_inner()) = consent;
        if let Some(path) = &self.path {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(bytes) = serde_json::to_vec_pretty(&consent)
                && let Err(err) = std::fs::write(path, bytes)
            {
                log::warn!("could not save provider settings: {err}");
            }
        }
        consent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consent_defaults_off_and_persists() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("providers.json");
        let s = ProviderSettings::new(Some(path.clone()));
        assert_eq!(s.get(), ProviderConsent::default());
        s.set(ProviderConsent {
            lyrics_online: true,
            ..ProviderConsent::default()
        });
        assert!(
            ProviderSettings::new(Some(path.clone()))
                .get()
                .lyrics_online
        );
        // Files from Phase 6 (without autoIdentify) still load.
        std::fs::write(&path, br#"{"lyricsOnline":false,"musicFingerprint":true}"#).unwrap();
        let old = ProviderSettings::new(Some(path.clone())).get();
        assert!(old.music_fingerprint && !old.auto_identify);
        std::fs::write(&path, b"not json").unwrap();
        assert_eq!(
            ProviderSettings::new(Some(path)).get(),
            ProviderConsent::default()
        );
    }
}
