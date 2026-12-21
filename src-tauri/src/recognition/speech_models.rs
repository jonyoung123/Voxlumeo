//! Local speech models: an explicit, operator-started download of official
//! whisper.cpp GGML files with known size and SHA-256, progress, disk-space
//! check, cancellation and removal. Nothing is downloaded automatically.
//!
//! Files live in `<app data>/models/`. Partial downloads are `*.part` and
//! are deleted on failure, on cancel and at startup.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelKind {
    /// whisper.cpp speech-to-text.
    Speech,
    /// Optional sound classifier (routing signal).
    SoundClassifier,
}

pub struct ModelSpec {
    pub id: &'static str,
    pub kind: ModelKind,
    pub license: &'static str,
    pub source: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    file: &'static str,
    url: &'static str,
    pub size: u64,
    sha256: &'static str,
    pub recommended: bool,
}

/// Official whisper.cpp conversions published by the whisper.cpp project
/// (MIT-licensed code; OpenAI Whisper weights, MIT). Size and SHA-256 are the
/// published Git LFS values, verified on 2026-12-17.
pub const CATALOG: &[ModelSpec] = &[
    ModelSpec {
        id: "base.en",
        kind: ModelKind::Speech,
        license: WHISPER_LICENSE,
        source: SOURCE,
        name: "Whisper base (English)",
        description: "Recommended. Good accuracy for sermons and readings; fast on Apple Silicon.",
        file: "ggml-base.en.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
        size: 147_964_211,
        sha256: "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002",
        recommended: true,
    },
    ModelSpec {
        id: "tiny.en",
        kind: ModelKind::Speech,
        license: WHISPER_LICENSE,
        source: SOURCE,
        name: "Whisper tiny (English)",
        description: "Smaller and faster, for older computers. Expect more mistakes.",
        file: "ggml-tiny.en.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin",
        size: 77_704_715,
        sha256: "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f",
        recommended: false,
    },
    // Google's YAMNet (AudioSet, Apache-2.0), unmodified tf2onnx export. The
    // URL pins the repository revision checked on 2026-12-17, so the
    // checksum cannot drift.
    ModelSpec {
        id: YAMNET_ID,
        kind: ModelKind::SoundClassifier,
        license: "Apache-2.0 (Google YAMNet)",
        source: "huggingface.co/audiomagic/yamnet-onnx",
        name: "YAMNet sound classifier",
        description: "Optional. Tells speech, music and singing apart more reliably than the built-in estimate. Runs on this computer.",
        file: "yamnet.onnx",
        url: "https://huggingface.co/audiomagic/yamnet-onnx/resolve/f25b741c2f0bdc6d7e6db24b5fddda23347dbafd/yamnet.onnx",
        size: 16_093_355,
        sha256: "d3835ffbbd4a1bb3e777f0ca217b5007907f5171dd5d17c4236b95b2af8f908e",
        recommended: false,
    },
];

pub const YAMNET_ID: &str = "yamnet";
const WHISPER_LICENSE: &str = "MIT (whisper.cpp and Whisper weights)";

pub const SOURCE: &str = "huggingface.co/ggerganov/whisper.cpp";
const HEADROOM: u64 = 200 * 1024 * 1024;

pub fn spec(id: &str) -> Option<&'static ModelSpec> {
    CATALOG.iter().find(|m| m.id == id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelState {
    NotInstalled,
    Downloading,
    Verifying,
    Installed,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub kind: ModelKind,
    pub name: String,
    pub description: String,
    pub size_bytes: u64,
    pub source: String,
    pub license: String,
    pub recommended: bool,
    pub state: ModelState,
    pub received_bytes: u64,
    pub message: Option<String>,
}

struct Job {
    cancel: Arc<AtomicBool>,
    received: Arc<AtomicU64>,
    verifying: Arc<AtomicBool>,
}

pub type ModelEmit = Arc<dyn Fn(ModelInfo) + Send + Sync>;
/// Called after a model is removed, so the worker can unload it.
pub type RemovedHook = Arc<dyn Fn(&str) + Send + Sync>;

pub struct ModelManager {
    dir: Option<PathBuf>,
    jobs: Mutex<HashMap<&'static str, Job>>,
    failures: Mutex<HashMap<&'static str, String>>,
    emit: ModelEmit,
    on_removed: Mutex<Option<RemovedHook>>,
}

/// Only official model hosts (and their CDN redirects) over HTTPS.
fn allowed_host(host: &str) -> bool {
    host == "huggingface.co"
        || host.ends_with(".huggingface.co")
        || host == "hf.co"
        || host.ends_with(".hf.co")
}

fn http_client() -> AppResult<reqwest::Client> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        let url = attempt.url();
        let ok = url.scheme() == "https" && url.host_str().is_some_and(allowed_host);
        if attempt.previous().len() > 5 {
            attempt.error("too many redirects")
        } else if ok {
            attempt.follow()
        } else {
            attempt.error("redirect to a host that is not allowed")
        }
    });
    reqwest::Client::builder()
        .user_agent(concat!("Voxlumeo/", env!("CARGO_PKG_VERSION")))
        .redirect(policy)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| AppError::Internal(e.to_string()))
}

#[cfg(unix)]
fn available_space(dir: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let path = CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `path` is a valid NUL-terminated string and `stat` is a valid
    // out-pointer for the duration of the call.
    let rc = unsafe { libc::statvfs(path.as_ptr(), &mut stat) };
    (rc == 0).then(|| (stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
}

#[cfg(not(unix))]
fn available_space(_dir: &Path) -> Option<u64> {
    None
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl ModelManager {
    pub fn new(dir: Option<PathBuf>, emit: ModelEmit) -> Self {
        let manager = Self {
            dir,
            jobs: Mutex::new(HashMap::new()),
            failures: Mutex::new(HashMap::new()),
            emit,
            on_removed: Mutex::new(None),
        };
        manager.clean_partials();
        manager
    }

    pub fn set_removed_hook(&self, hook: RemovedHook) {
        *self.on_removed.lock().unwrap_or_else(|e| e.into_inner()) = Some(hook);
    }

    fn clean_partials(&self) {
        let Some(dir) = &self.dir else { return };
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if entry.path().extension().is_some_and(|e| e == "part") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn path(&self, spec: &ModelSpec) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(spec.file))
    }

    /// The installed file, if present with the expected size. (The full
    /// checksum is verified once, at download time.)
    pub fn installed_path(&self, id: &str) -> Option<PathBuf> {
        let spec = spec(id)?;
        let path = self.path(spec)?;
        let meta = fs::metadata(&path).ok()?;
        (meta.is_file() && meta.len() == spec.size).then_some(path)
    }

    /// The model the transcriber should use: the recommended one if
    /// installed, otherwise any installed model.
    pub fn preferred(&self) -> Option<(&'static ModelSpec, PathBuf)> {
        let mut specs: Vec<&ModelSpec> = CATALOG
            .iter()
            .filter(|s| s.kind == ModelKind::Speech)
            .collect();
        specs.sort_by_key(|s| !s.recommended);
        specs
            .into_iter()
            .find_map(|s| self.installed_path(s.id).map(|p| (s, p)))
    }

    pub fn info(&self, spec: &'static ModelSpec) -> ModelInfo {
        let jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        let failures = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        let (state, received, message) = if let Some(job) = jobs.get(spec.id) {
            let state = if job.verifying.load(Ordering::Relaxed) {
                ModelState::Verifying
            } else {
                ModelState::Downloading
            };
            (state, job.received.load(Ordering::Relaxed), None)
        } else if self.installed_path(spec.id).is_some() {
            (ModelState::Installed, spec.size, None)
        } else if let Some(message) = failures.get(spec.id) {
            (ModelState::Failed, 0, Some(message.clone()))
        } else {
            (ModelState::NotInstalled, 0, None)
        };
        ModelInfo {
            id: spec.id.to_owned(),
            kind: spec.kind,
            name: spec.name.to_owned(),
            description: spec.description.to_owned(),
            size_bytes: spec.size,
            source: spec.source.to_owned(),
            license: spec.license.to_owned(),
            recommended: spec.recommended,
            state,
            received_bytes: received,
            message,
        }
    }

    pub fn list(&self) -> Vec<ModelInfo> {
        CATALOG.iter().map(|s| self.info(s)).collect()
    }

    pub fn installed_bytes(&self) -> u64 {
        CATALOG
            .iter()
            .filter(|s| self.installed_path(s.id).is_some())
            .map(|s| s.size)
            .sum()
    }

    /// Start an explicit download. Returns immediately; progress arrives as
    /// `model:progress` events.
    pub fn install(self: &Arc<Self>, id: &str) -> AppResult<ModelInfo> {
        let spec = spec(id).ok_or(AppError::NotFound("model"))?;
        let dir = self.dir.clone().ok_or(AppError::Missing(
            "No app data folder is available for models",
        ))?;
        if self.installed_path(id).is_some() {
            return Ok(self.info(spec));
        }
        fs::create_dir_all(&dir)?;
        if let Some(free) = available_space(&dir)
            && free < spec.size + HEADROOM
        {
            return Err(AppError::Unsupported(
                "Not enough free disk space for this model",
            ));
        }
        let job = Job {
            cancel: Arc::new(AtomicBool::new(false)),
            received: Arc::new(AtomicU64::new(0)),
            verifying: Arc::new(AtomicBool::new(false)),
        };
        let (cancel, received, verifying) = (
            job.cancel.clone(),
            job.received.clone(),
            job.verifying.clone(),
        );
        {
            let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
            if jobs.contains_key(spec.id) {
                drop(jobs);
                return Ok(self.info(spec));
            }
            jobs.insert(spec.id, job);
        }
        self.failures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(spec.id);
        let manager = self.clone();
        tauri::async_runtime::spawn(async move {
            let result = manager
                .download(spec, &dir, &cancel, &received, &verifying)
                .await;
            manager
                .jobs
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(spec.id);
            if let Err(message) = result
                && !cancel.load(Ordering::Relaxed)
            {
                manager
                    .failures
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(spec.id, message);
            }
            (manager.emit)(manager.info(spec));
        });
        let info = self.info(spec);
        (self.emit)(info.clone());
        Ok(info)
    }

    async fn download(
        &self,
        spec: &'static ModelSpec,
        dir: &Path,
        cancel: &AtomicBool,
        received: &AtomicU64,
        verifying: &AtomicBool,
    ) -> Result<(), String> {
        const NETWORK: &str = "The download failed. Check your internet connection and try again.";
        let part = dir.join(format!("{}.part", spec.file));
        let result = async {
            let client = http_client().map_err(|_| NETWORK.to_owned())?;
            let response = client
                .get(spec.url)
                .send()
                .await
                .map_err(|_| NETWORK.to_owned())?;
            if !response.status().is_success() {
                return Err(format!(
                    "The model server answered {}. Try again later.",
                    response.status().as_u16()
                ));
            }
            if response.content_length().is_some_and(|len| len != spec.size) {
                return Err("The model file on the server is not the expected size.".to_owned());
            }
            let mut file = fs::File::create(&part).map_err(|_| "Could not write the model file.".to_owned())?;
            let mut hasher = Sha256::new();
            let mut stream = response.bytes_stream();
            let mut total: u64 = 0;
            let mut last_emit = Instant::now();
            while let Some(chunk) = stream.next().await {
                if cancel.load(Ordering::Relaxed) {
                    return Err("cancelled".to_owned());
                }
                let chunk = chunk.map_err(|_| NETWORK.to_owned())?;
                total += chunk.len() as u64;
                if total > spec.size {
                    return Err("The model download was larger than expected.".to_owned());
                }
                hasher.update(&chunk);
                file.write_all(&chunk)
                    .map_err(|_| "Could not write the model file (is the disk full?).".to_owned())?;
                received.store(total, Ordering::Relaxed);
                if last_emit.elapsed() >= Duration::from_millis(250) {
                    last_emit = Instant::now();
                    (self.emit)(self.info(spec));
                }
            }
            verifying.store(true, Ordering::Relaxed);
            (self.emit)(self.info(spec));
            file.sync_all().map_err(|_| "Could not write the model file.".to_owned())?;
            drop(file);
            if total != spec.size {
                return Err(NETWORK.to_owned());
            }
            if hex(&hasher.finalize()) != spec.sha256 {
                return Err("The downloaded model did not match its published checksum, so it was discarded.".to_owned());
            }
            fs::rename(&part, dir.join(spec.file))
                .map_err(|_| "Could not install the model file.".to_owned())?;
            Ok(())
        }
        .await;
        if result.is_err() {
            let _ = fs::remove_file(&part);
        }
        result
    }

    pub fn cancel(&self, id: &str) -> AppResult<()> {
        let spec = spec(id).ok_or(AppError::NotFound("model"))?;
        if let Some(job) = self
            .jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(spec.id)
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    pub fn remove(&self, id: &str) -> AppResult<Vec<ModelInfo>> {
        let spec = spec(id).ok_or(AppError::NotFound("model"))?;
        if let Some(hook) = self
            .on_removed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            hook(spec.id);
        }
        if let Some(path) = self.path(spec)
            && path.exists()
        {
            fs::remove_file(path)?;
        }
        self.failures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(spec.id);
        let list = self.list();
        (self.emit)(self.info(spec));
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manager(dir: &Path) -> ModelManager {
        ModelManager::new(Some(dir.to_path_buf()), Arc::new(|_| {}))
    }

    #[test]
    fn only_official_hosts_are_allowed() {
        assert!(allowed_host("huggingface.co"));
        assert!(allowed_host("cdn-lfs.huggingface.co"));
        assert!(allowed_host("us.aws.cdn.hf.co"));
        assert!(!allowed_host("huggingface.co.evil.example"));
        assert!(!allowed_host("example.com"));
    }

    #[test]
    fn reports_state_from_files_and_cleans_partials() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("ggml-base.en.bin.part"), b"half").unwrap();
        let m = manager(dir.path());
        assert!(!dir.path().join("ggml-base.en.bin.part").exists());
        assert!(m.list().iter().all(|i| i.state == ModelState::NotInstalled));
        assert!(m.preferred().is_none());
        // A truncated file is not "installed".
        fs::write(dir.path().join("ggml-tiny.en.bin"), b"short").unwrap();
        assert!(m.installed_path("tiny.en").is_none());
    }

    #[test]
    fn unknown_models_are_rejected_and_removal_is_safe() {
        let dir = tempfile::tempdir().unwrap();
        let m = Arc::new(manager(dir.path()));
        assert!(matches!(m.install("../../etc"), Err(AppError::NotFound(_))));
        assert!(m.remove("base.en").is_ok());
    }

    #[test]
    fn hex_is_lowercase() {
        assert_eq!(hex(&[0xab, 0x01]), "ab01");
    }

    /// Real download through the app's own code path (official host,
    /// checksum, rename) plus a cancel. Run with
    /// `cargo test --release real_model_download -- --ignored --nocapture`.
    /// The optional YAMNet classifier through the same code path, then
    /// loaded and run: `cargo test --release real_yamnet_download -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_yamnet_download() {
        let dir = tempfile::tempdir().unwrap();
        let m = Arc::new(ModelManager::new(
            Some(dir.path().to_path_buf()),
            Arc::new(|_| {}),
        ));
        let started = Instant::now();
        m.install(YAMNET_ID).unwrap();
        loop {
            let info = m.info(spec(YAMNET_ID).unwrap());
            match info.state {
                ModelState::Installed => break,
                ModelState::Failed => panic!("download failed: {:?}", info.message),
                _ => std::thread::sleep(Duration::from_millis(200)),
            }
            assert!(started.elapsed() < Duration::from_secs(300), "timed out");
        }
        eprintln!(
            "yamnet installed and verified in {:.1}s",
            started.elapsed().as_secs_f32()
        );
        // It is not a speech model.
        assert!(m.preferred().is_none());
        let path = m.installed_path(YAMNET_ID).unwrap();
        let model = crate::recognition::classifier::yamnet::Yamnet::load(&path).unwrap();
        let silence = model
            .class_scores(&[0.0; crate::recognition::classifier::WINDOW_SAMPLES])
            .unwrap();
        assert_eq!(silence.len(), 521);
        m.remove(YAMNET_ID).unwrap();
        assert!(m.installed_path(YAMNET_ID).is_none());
    }

    #[test]
    #[ignore]
    fn real_model_download() {
        let dir = tempfile::tempdir().unwrap();
        let events = Arc::new(Mutex::new(0usize));
        let count = events.clone();
        let m = Arc::new(ModelManager::new(
            Some(dir.path().to_path_buf()),
            Arc::new(move |_| *count.lock().unwrap() += 1),
        ));
        let started = Instant::now();
        assert_eq!(m.install("tiny.en").unwrap().state, ModelState::Downloading);
        loop {
            let info = m.info(spec("tiny.en").unwrap());
            match info.state {
                ModelState::Installed => break,
                ModelState::Failed => panic!("download failed: {:?}", info.message),
                _ => std::thread::sleep(Duration::from_millis(200)),
            }
            assert!(started.elapsed() < Duration::from_secs(600), "timed out");
        }
        eprintln!(
            "tiny.en installed and verified in {:.1}s ({} progress events)",
            started.elapsed().as_secs_f32(),
            events.lock().unwrap()
        );
        assert!(m.preferred().is_some());

        // Cancel a second download part-way: no partial file remains.
        m.install("base.en").unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        m.cancel("base.en").unwrap();
        loop {
            let state = m.info(spec("base.en").unwrap()).state;
            if state == ModelState::NotInstalled {
                break;
            }
            assert_ne!(
                state,
                ModelState::Failed,
                "cancel must not count as failure"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(leftovers, vec!["ggml-tiny.en.bin".to_owned()]);
        m.remove("tiny.en").unwrap();
        assert!(m.preferred().is_none());
    }
}
