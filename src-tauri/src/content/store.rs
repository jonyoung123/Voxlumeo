//! App-local storage for content the user explicitly imported.
//!
//! Layout: `<app data>/library/{songs,books}/<id>.json`. Only imported,
//! authorised content lives here: never recognition results, transcripts or
//! presented items (AGENTS.md §6). Ids are generated here and validated on
//! every call, so the frontend can never name an arbitrary path.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryKind {
    Songs,
    Books,
}

impl LibraryKind {
    fn dir(self) -> &'static str {
        match self {
            LibraryKind::Songs => "songs",
            LibraryKind::Books => "books",
        }
    }
}

/// Upper bound on stored items per kind (bounded local data).
pub const MAX_ITEMS: usize = 500;

pub struct LibraryStore {
    root: PathBuf,
}

pub fn new_import_id() -> AppResult<String> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(format!(
        "imp-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

pub fn is_import_id(id: &str) -> bool {
    id.len() <= 40
        && id.starts_with("imp-")
        && id[4..]
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        && id.len() > 4
}

impl LibraryStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into().join("library"),
        }
    }

    fn path(&self, kind: LibraryKind, id: &str) -> AppResult<PathBuf> {
        if !is_import_id(id) {
            return Err(AppError::InvalidInput("unknown item"));
        }
        Ok(self.root.join(kind.dir()).join(format!("{id}.json")))
    }

    pub fn count(&self, kind: LibraryKind) -> usize {
        fs::read_dir(self.root.join(kind.dir()))
            .map(|entries| entries.filter_map(Result::ok).count())
            .unwrap_or(0)
    }

    pub fn save<T: Serialize>(&self, kind: LibraryKind, id: &str, value: &T) -> AppResult<()> {
        if self.count(kind) >= MAX_ITEMS {
            return Err(AppError::TooLarge(
                "The library is full (500 items). Remove something first",
            ));
        }
        let path = self.path(kind, id)?;
        fs::create_dir_all(path.parent().expect("library dir"))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(value)?)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn load_all<T: DeserializeOwned>(&self, kind: LibraryKind) -> Vec<T> {
        let Ok(entries) = fs::read_dir(self.root.join(kind.dir())) else {
            return Vec::new();
        };
        entries
            .filter_map(Result::ok)
            .filter(|e| {
                e.path().extension().is_some_and(|x| x == "json")
                    && e.path()
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .is_some_and(is_import_id)
            })
            .take(MAX_ITEMS)
            .filter_map(|e| fs::read(e.path()).ok())
            // A damaged file is skipped rather than failing the whole library.
            .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
            .collect()
    }

    pub fn remove(&self, kind: LibraryKind, id: &str) -> AppResult<()> {
        let path = self.path(kind, id)?;
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(AppError::NotFound("item")),
            Err(e) => Err(e.into()),
        }
    }

    pub fn usage_bytes(&self, kind: LibraryKind) -> u64 {
        fs::read_dir(self.root.join(kind.dir()))
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .filter_map(|e| e.metadata().ok())
                    .map(|m| m.len())
                    .sum()
            })
            .unwrap_or(0)
    }

    /// Remove interrupted writes left by a crash (startup hygiene).
    pub fn clean_temporary(&self) {
        for kind in [LibraryKind::Songs, LibraryKind::Books] {
            if let Ok(entries) = fs::read_dir(self.root.join(kind.dir())) {
                for entry in entries.filter_map(Result::ok) {
                    if entry.path().to_string_lossy().ends_with(".json.tmp") {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_loads_and_removes_by_generated_id() {
        let dir = tempfile::tempdir().unwrap();
        let store = LibraryStore::new(dir.path());
        let id = new_import_id().unwrap();
        assert!(is_import_id(&id));
        store
            .save(LibraryKind::Songs, &id, &serde_json::json!({ "x": 1 }))
            .unwrap();
        let all: Vec<serde_json::Value> = store.load_all(LibraryKind::Songs);
        assert_eq!(all.len(), 1);
        assert!(store.usage_bytes(LibraryKind::Songs) > 0);
        store.remove(LibraryKind::Songs, &id).unwrap();
        assert_eq!(store.count(LibraryKind::Songs), 0);
    }

    #[test]
    fn rejects_ids_that_could_name_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = LibraryStore::new(dir.path());
        for bad in [
            "../x",
            "imp-../../a",
            "orthodoxy",
            "imp-",
            "imp-ABC",
            "imp-12/3",
        ] {
            assert!(store.remove(LibraryKind::Books, bad).is_err(), "{bad}");
        }
    }
}
