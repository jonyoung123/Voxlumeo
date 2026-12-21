//! Read-only access to bundled content in `public/data/`.
//!
//! The same files are served to the webview as static assets (the Bible
//! reader fetches chapters directly) and read here to build search indexes,
//! so bundled text is never duplicated. In release builds the files come
//! from the assets embedded in the executable; debug builds read the source
//! folder so `tauri dev` works without a prior static export.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Runtime};

pub trait ContentAssets: Send + Sync {
    /// `path` is relative to `public/`, e.g. `data/bibles/web/JHN.json`.
    fn read(&self, path: &str) -> Option<Vec<u8>>;
}

/// Only fixed, internal paths are ever requested; reject anything else.
fn is_safe_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
}

pub struct FsAssets {
    root: PathBuf,
}

impl FsAssets {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The repository's `public/` folder (debug builds and tests).
    pub fn source_tree() -> Self {
        Self::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../public"))
    }
}

impl ContentAssets for FsAssets {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if !is_safe_relative(path) {
            return None;
        }
        std::fs::read(self.root.join(path)).ok()
    }
}

pub struct TauriAssets<R: Runtime> {
    app: AppHandle<R>,
    #[cfg(debug_assertions)]
    source: FsAssets,
}

impl<R: Runtime> TauriAssets<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self {
            app,
            #[cfg(debug_assertions)]
            source: FsAssets::source_tree(),
        }
    }
}

impl<R: Runtime> ContentAssets for TauriAssets<R> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if !is_safe_relative(path) {
            return None;
        }
        #[cfg(debug_assertions)]
        if let Some(bytes) = self.source.read(path) {
            return Some(bytes);
        }
        self.app
            .asset_resolver()
            .get(format!("/{path}"))
            .map(|asset| asset.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        assert!(is_safe_relative("data/bibles/web/JHN.json"));
        for bad in [
            "../secret",
            "/etc/passwd",
            "data/../x",
            "data//x",
            "data/x?y",
            "",
        ] {
            assert!(!is_safe_relative(bad), "{bad}");
        }
        assert!(FsAssets::source_tree().read("../package.json").is_none());
    }
}
