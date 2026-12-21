//! Local content: Bible editions, hymns/songs and books, their indexes and
//! authorised imports. Owner of all content retrieval (ADR-0001 §4).
//!
//! Indexes are built lazily on first use (off the IPC thread) and kept in
//! memory for the app's lifetime; imports invalidate the affected library.

pub mod assets;
pub mod bible;
pub mod books;
pub mod catalog;
pub mod epub;
pub mod lrc;
pub mod markup;
pub mod reference;
pub mod songs;
pub mod songselect;
pub mod store;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};

use serde::{Deserialize, Serialize};

use assets::ContentAssets;
use bible::BibleEdition;
use books::{BookDoc, BookLibrary, BookMeta, ImportHints};
use catalog::{Catalog, read_json};
use songs::{SongLibrary, SongSummary};
use store::{LibraryKind, LibraryStore, new_import_id};

use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ContentSource {
    #[default]
    Bundled,
    Imported,
}

pub const MAX_IMPORT_LINE_CHARS: usize = 300;
/// Largest file accepted for import.
pub const MAX_UPLOAD_BYTES: usize = 20 * 1024 * 1024;

/// A user-selected file sent from the webview (bytes, never a path).
#[derive(Debug, Default)]
pub struct Upload {
    pub file_name: String,
    pub bytes: Vec<u8>,
    pub title: Option<String>,
    pub author: Option<String>,
    pub rights_confirmed: bool,
}

impl Upload {
    fn extension(&self) -> String {
        self.file_name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .unwrap_or_default()
    }

    fn validate(&self) -> AppResult<()> {
        if !self.rights_confirmed {
            return Err(AppError::InvalidInput(
                "confirm that you have the right to use and display this text",
            ));
        }
        if self.bytes.is_empty() {
            return Err(AppError::InvalidInput("the file is empty"));
        }
        if self.bytes.len() > MAX_UPLOAD_BYTES {
            return Err(AppError::TooLarge("Files over 20 MB cannot be imported"));
        }
        Ok(())
    }

    fn text(&self) -> AppResult<&str> {
        let text = std::str::from_utf8(&self.bytes)
            .map_err(|_| AppError::Unsupported("Only UTF-8 text files can be imported"))?;
        Ok(text.trim_start_matches('\u{feff}'))
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryUsage {
    pub imported_songs: usize,
    pub imported_books: usize,
    pub imported_bytes: u64,
}

#[derive(Deserialize)]
struct BookManifest {
    books: Vec<BookMeta>,
}

pub struct ContentState {
    assets: Arc<dyn ContentAssets>,
    store: Option<LibraryStore>,
    catalog: Mutex<Option<Arc<Catalog>>>,
    editions: Mutex<HashMap<String, Arc<BibleEdition>>>,
    songs: RwLock<Option<Arc<SongLibrary>>>,
    books: RwLock<Option<Arc<BookLibrary>>>,
    /// Serialises index builds so concurrent first searches build once.
    build: Mutex<()>,
}

fn poisoned<T>(_: T) -> AppError {
    AppError::Internal("content state lock poisoned".into())
}

impl ContentState {
    pub fn new(assets: Arc<dyn ContentAssets>, store: Option<LibraryStore>) -> Self {
        if let Some(store) = &store {
            store.clean_temporary();
        }
        Self {
            assets,
            store,
            catalog: Mutex::new(None),
            editions: Mutex::new(HashMap::new()),
            songs: RwLock::new(None),
            books: RwLock::new(None),
            build: Mutex::new(()),
        }
    }

    pub fn catalog(&self) -> AppResult<Arc<Catalog>> {
        let mut slot = self.catalog.lock().map_err(poisoned)?;
        if let Some(catalog) = slot.as_ref() {
            return Ok(catalog.clone());
        }
        let catalog = Arc::new(Catalog::load(self.assets.as_ref())?);
        *slot = Some(catalog.clone());
        Ok(catalog)
    }

    pub fn edition(&self, id: &str) -> AppResult<Arc<BibleEdition>> {
        if let Some(edition) = self.editions.lock().map_err(poisoned)?.get(id) {
            return Ok(edition.clone());
        }
        let catalog = self.catalog()?;
        if catalog.edition(id).is_none() {
            return Err(AppError::NotFound("Bible edition"));
        }
        let _guard = self.build.lock().map_err(poisoned)?;
        if let Some(edition) = self.editions.lock().map_err(poisoned)?.get(id) {
            return Ok(edition.clone());
        }
        let edition = Arc::new(BibleEdition::load(self.assets.as_ref(), &catalog, id)?);
        self.editions
            .lock()
            .map_err(poisoned)?
            .insert(id.to_owned(), edition.clone());
        Ok(edition)
    }

    pub fn songs(&self) -> AppResult<Arc<SongLibrary>> {
        if let Some(lib) = self.songs.read().map_err(poisoned)?.as_ref() {
            return Ok(lib.clone());
        }
        let _guard = self.build.lock().map_err(poisoned)?;
        if let Some(lib) = self.songs.read().map_err(poisoned)?.as_ref() {
            return Ok(lib.clone());
        }
        let bytes = self
            .assets
            .read("data/hymns/hymns.json")
            .ok_or(AppError::NotFound("hymn library"))?;
        let mut all = songs::parse_bundled(&bytes)?;
        if let Some(store) = &self.store {
            all.extend(
                store
                    .load_all::<songs::Song>(LibraryKind::Songs)
                    .into_iter()
                    .map(|mut s| {
                        s.source = ContentSource::Imported;
                        s
                    }),
            );
        }
        let lib = Arc::new(SongLibrary::new(all));
        *self.songs.write().map_err(poisoned)? = Some(lib.clone());
        Ok(lib)
    }

    pub fn books(&self) -> AppResult<Arc<BookLibrary>> {
        if let Some(lib) = self.books.read().map_err(poisoned)?.as_ref() {
            return Ok(lib.clone());
        }
        let _guard = self.build.lock().map_err(poisoned)?;
        if let Some(lib) = self.books.read().map_err(poisoned)?.as_ref() {
            return Ok(lib.clone());
        }
        let manifest: BookManifest = read_json(self.assets.as_ref(), "data/books/manifest.json")?;
        let mut docs = Vec::new();
        for meta in manifest.books {
            if !meta
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                continue;
            }
            let mut doc: BookDoc = read_json(
                self.assets.as_ref(),
                &format!("data/books/{}.json", meta.id),
            )?;
            doc.meta.source = ContentSource::Bundled;
            docs.push(doc);
        }
        if let Some(store) = &self.store {
            docs.extend(
                store
                    .load_all::<BookDoc>(LibraryKind::Books)
                    .into_iter()
                    .map(|mut d| {
                        d.meta.source = ContentSource::Imported;
                        d
                    }),
            );
        }
        let lib = Arc::new(BookLibrary::new(docs));
        *self.books.write().map_err(poisoned)? = Some(lib.clone());
        Ok(lib)
    }

    fn store(&self) -> AppResult<&LibraryStore> {
        self.store.as_ref().ok_or(AppError::Unsupported(
            "Local library storage is not available",
        ))
    }

    pub fn import_song(&self, upload: Upload) -> AppResult<SongSummary> {
        upload.validate()?;
        let id = new_import_id()?;
        let text = songselect::decode_text(&upload.bytes)?;
        let title = upload.title.clone();
        let song = match upload.extension().as_str() {
            "txt" => match songselect::song_from_songselect_txt(id.clone(), &text, title.clone()) {
                Some(song) => song?,
                None => songs::song_from_text(id.clone(), &text, title)?,
            },
            "lrc" => songs::song_from_lrc(id.clone(), &text, title)?,
            "usr" => songselect::song_from_usr(id.clone(), &text, title)?,
            _ => {
                return Err(AppError::Unsupported(
                    "Choose a .txt, .lrc or SongSelect .usr lyrics file",
                ));
            }
        };
        let mut song = song;
        if let Some(author) = upload.author.filter(|a| !a.trim().is_empty()) {
            song.authors = vec![author.trim().chars().take(200).collect()];
        }
        self.store()?.save(LibraryKind::Songs, &id, &song)?;
        *self.songs.write().map_err(poisoned)? = None;
        self.songs()?
            .summaries()
            .into_iter()
            .find(|s| s.id == id)
            .ok_or(AppError::Internal("imported song missing".into()))
    }

    pub fn remove_song(&self, id: &str) -> AppResult<()> {
        self.store()?.remove(LibraryKind::Songs, id)?;
        *self.songs.write().map_err(poisoned)? = None;
        Ok(())
    }

    pub fn import_book(&self, upload: Upload) -> AppResult<BookMeta> {
        upload.validate()?;
        let id = new_import_id()?;
        let hints = ImportHints {
            title: upload.title.clone(),
            author: upload.author.clone(),
        };
        let doc = match upload.extension().as_str() {
            "txt" => books::book_from_text(id.clone(), upload.text()?, hints)?,
            "epub" => books::book_from_epub(id.clone(), upload.bytes, hints)?,
            "pdf" => {
                return Err(AppError::Unsupported(
                    "PDF import is not supported yet. Use a DRM-free EPUB or a plain-text file",
                ));
            }
            _ => {
                return Err(AppError::Unsupported(
                    "Choose a .txt or DRM-free .epub file",
                ));
            }
        };
        self.store()?.save(LibraryKind::Books, &id, &doc)?;
        *self.books.write().map_err(poisoned)? = None;
        Ok(doc.meta)
    }

    pub fn remove_book(&self, id: &str) -> AppResult<()> {
        self.store()?.remove(LibraryKind::Books, id)?;
        *self.books.write().map_err(poisoned)? = None;
        Ok(())
    }

    pub fn usage(&self) -> LibraryUsage {
        match &self.store {
            Some(store) => LibraryUsage {
                imported_songs: store.count(LibraryKind::Songs),
                imported_books: store.count(LibraryKind::Books),
                imported_bytes: store.usage_bytes(LibraryKind::Songs)
                    + store.usage_bytes(LibraryKind::Books),
            },
            None => LibraryUsage {
                imported_songs: 0,
                imported_books: 0,
                imported_bytes: 0,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assets::FsAssets;

    fn state(dir: &std::path::Path) -> ContentState {
        ContentState::new(
            Arc::new(FsAssets::source_tree()),
            Some(LibraryStore::new(dir)),
        )
    }

    #[test]
    fn imports_require_rights_confirmation_and_known_types() {
        let dir = tempfile::tempdir().unwrap();
        let content = state(dir.path());
        let mut upload = Upload {
            file_name: "song.txt".into(),
            bytes: b"Title\n\nline one\nline two".to_vec(),
            ..Upload::default()
        };
        assert_eq!(
            content
                .import_song(Upload {
                    ..upload_clone(&upload)
                })
                .err()
                .unwrap()
                .code(),
            "invalid_input"
        );
        upload.rights_confirmed = true;
        let summary = content.import_song(upload_clone(&upload)).unwrap();
        assert_eq!(summary.title, "Title");
        assert!(content.songs().unwrap().get(&summary.id).is_some());
        upload.file_name = "song.exe".into();
        assert_eq!(
            content.import_song(upload).err().unwrap().code(),
            "unsupported"
        );
        content.remove_song(&summary.id).unwrap();
        assert!(content.songs().unwrap().get(&summary.id).is_none());
        assert_eq!(content.usage().imported_songs, 0);
    }

    #[test]
    fn book_import_round_trip_and_pdf_is_honestly_unsupported() {
        let dir = tempfile::tempdir().unwrap();
        let content = state(dir.path());
        let meta = content
            .import_book(Upload {
                file_name: "book.epub".into(),
                bytes: epub::tests::sample_epub(),
                rights_confirmed: true,
                ..Upload::default()
            })
            .unwrap();
        let hits = content
            .books()
            .unwrap()
            .search("the lamp was lit at dusk", Some(&meta.id), 3);
        assert_eq!(hits[0].book_id, meta.id);
        let pdf = content.import_book(Upload {
            file_name: "x.pdf".into(),
            bytes: b"%PDF".to_vec(),
            rights_confirmed: true,
            ..Upload::default()
        });
        assert_eq!(pdf.err().unwrap().code(), "unsupported");
    }

    fn upload_clone(u: &Upload) -> Upload {
        Upload {
            file_name: u.file_name.clone(),
            bytes: u.bytes.clone(),
            title: u.title.clone(),
            author: u.author.clone(),
            rights_confirmed: u.rights_confirmed,
        }
    }
}
