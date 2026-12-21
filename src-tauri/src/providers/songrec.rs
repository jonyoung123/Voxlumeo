//! Experimental recorded-music identification through SongRec
//! (https://github.com/marin-m/songrec, GPL-3.0), an unofficial Shazam
//! client. Voxlumeo does not bundle it. It only runs a binary the user
//! installed themselves, from a fixed list of locations, with fixed
//! arguments (never a user-supplied command or a shell).
//!
//! - Off until the operator opts in to sending audio fingerprints online.
//! - Uses audio already captured by the single session (never opens a
//!   microphone): the last few seconds are written to a private temporary
//!   WAV, passed to `songrec audio-file-to-recognized-song`, and deleted.
//! - Identifies *recordings*. It cannot recognise live singing, humming or
//!   covers; those go through local lyric matching or manual search.
//! - SongRec's macOS support is unofficial; when it is missing, the UI says
//!   so and the local/manual workflows remain.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::errors::{AppError, AppResult};

pub const CLIP_SECONDS: u64 = 10;
const COOLDOWN: Duration = Duration::from_secs(15);
const TIMEOUT: Duration = Duration::from_secs(45);
const TEMP_PREFIX: &str = "vx-clip-";

/// Where a user-installed SongRec is looked for (Homebrew, cargo, system).
fn candidates() -> Vec<PathBuf> {
    let mut paths = vec![
        PathBuf::from("/opt/homebrew/bin/songrec"),
        PathBuf::from("/usr/local/bin/songrec"),
        PathBuf::from("/usr/bin/songrec"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        paths.push(Path::new(&home).join(".cargo/bin/songrec"));
    }
    paths
}

#[cfg(unix)]
fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(path: &Path) -> bool {
    path.is_file()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongRecStatus {
    pub installed: bool,
    /// Which install location was found (shown to the operator).
    pub location: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingMatch {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    /// Position in the recording reported by the provider, in seconds. Its
    /// reference point is not documented by SongRec, so Voxlumeo shows it but
    /// never uses it to drive lyrics automatically.
    pub provider_offset_sec: Option<f64>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
pub enum IdentifyOutcome {
    Match {
        #[serde(flatten)]
        recording: RecordingMatch,
        /// A song with this title is in the local library.
        library_song_id: Option<String>,
    },
    NoMatch,
}

/// Parse the Shazam-style JSON SongRec prints. Defensive: every field is
/// optional; no match (or an unreadable reply) yields `None`.
pub fn parse_response(text: &str) -> Option<RecordingMatch> {
    let start = text.find('{')?;
    let value: Value = serde_json::from_str(text[start..].trim()).ok()?;
    let has_match = value
        .get("matches")
        .and_then(Value::as_array)
        .is_some_and(|m| !m.is_empty());
    let track = value.get("track")?;
    if !has_match {
        return None;
    }
    let title = track.get("title")?.as_str()?.trim().to_owned();
    if title.is_empty() {
        return None;
    }
    let artist = track
        .get("subtitle")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    let album = track
        .get("sections")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("metadata").and_then(Value::as_array))
        .flatten()
        .find(|m| m.get("title").and_then(Value::as_str) == Some("Album"))
        .and_then(|m| m.get("text").and_then(Value::as_str))
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let offset = value
        .get("matches")
        .and_then(Value::as_array)
        .and_then(|m| m.first())
        .and_then(|m| m.get("offset"))
        .and_then(Value::as_f64)
        .filter(|o| o.is_finite() && *o >= 0.0);
    Some(RecordingMatch {
        title: title.chars().take(200).collect(),
        artist: artist.chars().take(200).collect(),
        album,
        provider_offset_sec: offset,
        source: "Shazam via SongRec (experimental, unofficial)".into(),
    })
}

/// Deletes the temporary clip however the identification ends.
struct TempClip(PathBuf);

impl Drop for TempClip {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn random_name() -> AppResult<String> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(format!(
        "{TEMP_PREFIX}{}.wav",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

pub struct SongRec {
    temp_dir: Option<PathBuf>,
    last: Mutex<Option<Instant>>,
}

impl SongRec {
    pub fn new(temp_dir: Option<PathBuf>) -> Self {
        let s = Self {
            temp_dir,
            last: Mutex::new(None),
        };
        s.clean_orphans();
        s
    }

    /// Remove clips left behind by a crash.
    fn clean_orphans(&self) {
        let Some(dir) = &self.temp_dir else { return };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(TEMP_PREFIX) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    pub fn binary() -> Option<PathBuf> {
        candidates().into_iter().find(|p| executable(p))
    }

    pub fn status() -> SongRecStatus {
        let found = Self::binary();
        SongRecStatus {
            installed: found.is_some(),
            location: found.map(|p| p.display().to_string()),
        }
    }

    fn write_clip(&self, samples: &[f32]) -> AppResult<TempClip> {
        let dir = self
            .temp_dir
            .as_ref()
            .ok_or(AppError::Missing("No temporary folder is available"))?;
        std::fs::create_dir_all(dir)?;
        let path = dir.join(random_name()?);
        let clip = TempClip(path.clone());
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer =
            hound::WavWriter::create(&path, spec).map_err(|e| AppError::Internal(e.to_string()))?;
        for s in samples {
            let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            writer
                .write_sample(v)
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
        writer
            .finalize()
            .map_err(|e| AppError::Internal(e.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(clip)
    }

    /// Identify a recording from already-captured 16 kHz mono audio.
    pub async fn identify(&self, samples: Vec<f32>) -> AppResult<Option<RecordingMatch>> {
        let binary = Self::binary().ok_or(AppError::Missing(
            "SongRec is not installed, so recordings cannot be identified. Search your library or look up lyrics instead",
        ))?;
        if samples.len() < 16_000 * 4 {
            return Err(AppError::Unsupported(
                "Not enough audio yet. Let the music play for a few seconds and try again",
            ));
        }
        {
            let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
            if last.is_some_and(|at| at.elapsed() < COOLDOWN) {
                return Err(AppError::Provider(
                    "Please wait a few seconds between identification requests",
                ));
            }
            *last = Some(Instant::now());
        }
        let clip = self.write_clip(&samples)?;
        drop(samples);
        let run = tokio::process::Command::new(&binary)
            .arg("audio-file-to-recognized-song")
            .arg(&clip.0)
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(TIMEOUT, run)
            .await
            .map_err(|_| AppError::Provider("The recognition service did not answer in time"))?
            .map_err(|_| AppError::Provider("SongRec could not be started"))?;
        drop(clip);
        if !output.status.success() {
            return Err(AppError::Provider(
                "SongRec could not identify this audio (the service may be unavailable)",
            ));
        }
        Ok(parse_response(&String::from_utf8_lossy(&output.stdout)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shape follows the Shazam reply SongRec prints; the fixture is
    // invented for tests (no real track metadata).
    const MATCH: &str = r#"{"matches":[{"id":"1","offset":84.27,"timeskew":0.0,"frequencyskew":0.0}],
      "track":{"title":"Fixture Song","subtitle":"Fixture Artist",
        "sections":[{"type":"SONG","metadata":[{"title":"Album","text":"Fixture Album"},{"title":"Released","text":"2020"}]}]},
      "timestamp":1,"tagid":"x"}"#;

    #[test]
    fn parses_a_match_defensively() {
        let m = parse_response(MATCH).unwrap();
        assert_eq!(m.title, "Fixture Song");
        assert_eq!(m.artist, "Fixture Artist");
        assert_eq!(m.album.as_deref(), Some("Fixture Album"));
        assert_eq!(m.provider_offset_sec, Some(84.27));
        // Leading log noise before the JSON is tolerated.
        assert!(parse_response(&format!("info: something\n{MATCH}")).is_some());
    }

    #[test]
    fn no_match_and_garbage_are_none() {
        assert!(parse_response(r#"{"matches":[],"timestamp":1}"#).is_none());
        assert!(parse_response(r#"{"matches":[{"offset":1}],"track":{"title":"  "}}"#).is_none());
        assert!(parse_response("not json").is_none());
        assert!(parse_response("").is_none());
    }

    #[test]
    fn clips_are_private_and_always_deleted() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("vx-clip-old.wav"), b"x").unwrap();
        let s = SongRec::new(Some(dir.path().to_path_buf()));
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            0,
            "orphans cleaned"
        );
        let clip = s.write_clip(&vec![0.1; 16_000]).unwrap();
        let path = clip.0.clone();
        assert!(path.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        drop(clip);
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn refuses_short_audio_or_a_missing_binary() {
        let s = SongRec::new(None);
        let result = s.identify(vec![0.0; 100]).await;
        assert!(result.is_err());
    }
}
