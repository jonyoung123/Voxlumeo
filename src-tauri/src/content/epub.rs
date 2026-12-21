//! DRM-free EPUB text extraction with strict limits.
//!
//! Archives are read entirely in memory: nothing is ever extracted to disk,
//! so there is no zip-slip path. Every entry is still path-normalised and
//! must stay inside the archive, sizes are capped (per entry and in total,
//! which also defuses zip bombs) and encrypted (DRM) books are refused.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use zip::ZipArchive;

use super::books::BookChapter;
use super::markup::{Item, extract_html, scan};
use crate::errors::{AppError, AppResult};

const MAX_ENTRIES: usize = 5_000;
const MAX_ENTRY_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;

pub struct EpubText {
    pub title: Option<String>,
    pub author: Option<String>,
    pub language: Option<String>,
    pub chapters: Vec<BookChapter>,
}

struct Archive {
    zip: ZipArchive<Cursor<Vec<u8>>>,
    read_total: u64,
}

impl Archive {
    fn read(&mut self, name: &str) -> AppResult<Option<String>> {
        let mut entry = match self.zip.by_name(name) {
            Ok(entry) => entry,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(_) => return Err(AppError::Unsupported("The EPUB archive is damaged")),
        };
        if entry.size() > MAX_ENTRY_BYTES {
            return Err(AppError::TooLarge("A chapter inside the EPUB is too large"));
        }
        let mut bytes = Vec::new();
        // Never trust the declared size: cap what is actually decompressed.
        entry
            .by_ref()
            .take(MAX_ENTRY_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| AppError::Unsupported("The EPUB archive is damaged"))?;
        if bytes.len() as u64 > MAX_ENTRY_BYTES {
            return Err(AppError::TooLarge("A chapter inside the EPUB is too large"));
        }
        self.read_total += bytes.len() as u64;
        if self.read_total > MAX_TOTAL_BYTES {
            return Err(AppError::TooLarge(
                "The EPUB expands to more text than Voxlumeo supports",
            ));
        }
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }
}

/// Resolve `href` relative to the directory `base` inside the archive.
/// Returns `None` for anything absolute, remote or escaping the archive root.
pub fn resolve_inside(base: &str, href: &str) -> Option<String> {
    let href = href.split('#').next()?.split('?').next()?;
    if href.is_empty() || href.contains("://") || href.starts_with('/') || href.contains('\\') {
        return None;
    }
    let decoded = percent_decode(href)?;
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

pub(crate) fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = input.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn first_text(items: &[Item<'_>], tag: &str) -> Option<String> {
    let start = items
        .iter()
        .position(|i| matches!(i, Item::Open { name, self_closing: false, .. } if name == tag))?;
    let mut text = String::new();
    for item in &items[start + 1..] {
        match item {
            Item::Text(t) => text.push_str(t),
            Item::Close { name } if name == tag => break,
            _ => {}
        }
    }
    let text = super::markup::decode_entities(text.trim());
    (!text.is_empty()).then_some(text)
}

pub fn extract(bytes: Vec<u8>) -> AppResult<EpubText> {
    let zip = ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| AppError::Unsupported("This file is not a valid EPUB"))?;
    if zip.len() > MAX_ENTRIES {
        return Err(AppError::TooLarge("The EPUB contains too many files"));
    }
    let mut archive = Archive { zip, read_total: 0 };

    if archive.read("META-INF/rights.xml")?.is_some() {
        return Err(AppError::Unsupported(
            "This EPUB is DRM-protected. Voxlumeo only imports DRM-free books",
        ));
    }
    if let Some(encryption) = archive.read("META-INF/encryption.xml")? {
        let encrypts_text = scan(&encryption).iter().any(|item| match item {
            Item::Open { name, attrs, .. } if name == "cipherreference" => {
                attrs.get("uri").is_some_and(|u| {
                    u.ends_with(".xhtml") || u.ends_with(".html") || u.ends_with(".htm")
                })
            }
            _ => false,
        });
        if encrypts_text {
            return Err(AppError::Unsupported(
                "This EPUB is DRM-protected. Voxlumeo only imports DRM-free books",
            ));
        }
    }

    let container = archive
        .read("META-INF/container.xml")?
        .ok_or(AppError::Unsupported("This file is not a valid EPUB"))?;
    let opf_path = scan(&container)
        .into_iter()
        .find_map(|item| match item {
            Item::Open {
                name, mut attrs, ..
            } if name == "rootfile" => attrs.remove("full-path"),
            _ => None,
        })
        .and_then(|p| resolve_inside("", &p))
        .ok_or(AppError::Unsupported("This file is not a valid EPUB"))?;
    let opf = archive
        .read(&opf_path)?
        .ok_or(AppError::Unsupported("This file is not a valid EPUB"))?;
    let opf_dir = opf_path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");

    let items = scan(&opf);
    let mut manifest: HashMap<String, (String, String)> = HashMap::new();
    let mut spine: Vec<String> = Vec::new();
    for item in &items {
        if let Item::Open { name, attrs, .. } = item {
            match name.as_str() {
                "item" => {
                    if let (Some(id), Some(href)) = (attrs.get("id"), attrs.get("href")) {
                        let media = attrs.get("media-type").cloned().unwrap_or_default();
                        manifest.insert(id.clone(), (href.clone(), media));
                    }
                }
                "itemref" => {
                    if attrs.get("linear").is_none_or(|l| l != "no")
                        && let Some(idref) = attrs.get("idref")
                    {
                        spine.push(idref.clone());
                    }
                }
                _ => {}
            }
        }
    }

    let mut chapters = Vec::new();
    for idref in spine {
        let Some((href, media)) = manifest.get(&idref) else {
            continue;
        };
        if !(media.contains("html")
            || href.ends_with(".xhtml")
            || href.ends_with(".html")
            || href.ends_with(".htm"))
        {
            continue;
        }
        let Some(path) = resolve_inside(opf_dir, href) else {
            continue;
        };
        let Some(html) = archive.read(&path)? else {
            continue;
        };
        let text = extract_html(&html);
        if text.paragraphs.is_empty() {
            continue;
        }
        let n = chapters.len() + 1;
        chapters.push(BookChapter {
            title: text.heading.unwrap_or_else(|| format!("Section {n}")),
            paragraphs: text.paragraphs,
        });
    }
    if chapters.is_empty() {
        return Err(AppError::Unsupported(
            "No readable text was found in the EPUB",
        ));
    }
    Ok(EpubText {
        title: first_text(&items, "title"),
        author: first_text(&items, "creator"),
        language: first_text(&items, "language"),
        chapters,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    pub fn build_epub(files: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut out);
            let opts = SimpleFileOptions::default();
            for (name, body) in files {
                zip.start_file(*name, opts).unwrap();
                zip.write_all(body.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        }
        out.into_inner()
    }

    pub fn sample_epub() -> Vec<u8> {
        build_epub(&[
            ("mimetype", "application/epub+zip"),
            (
                "META-INF/container.xml",
                r#"<container><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            ),
            (
                "OEBPS/content.opf",
                r#"<package><metadata><dc:title>A Small Test Book</dc:title><dc:creator>Test Author</dc:creator><dc:language>en</dc:language></metadata>
<manifest><item id="c1" href="text/ch%201.xhtml" media-type="application/xhtml+xml"/><item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/><item id="evil" href="../../etc/passwd" media-type="application/xhtml+xml"/></manifest>
<spine><itemref idref="c1"/><itemref idref="evil"/><itemref idref="c2"/></spine></package>"#,
            ),
            (
                "OEBPS/text/ch 1.xhtml",
                "<html><body><h1>First</h1><p>The lamp was lit at dusk.</p></body></html>",
            ),
            (
                "OEBPS/text/ch2.xhtml",
                "<html><body><p>Morning came quietly over the hills.</p></body></html>",
            ),
        ])
    }

    #[test]
    fn extracts_spine_in_order_and_ignores_escaping_paths() {
        let text = extract(sample_epub()).unwrap();
        assert_eq!(text.title.as_deref(), Some("A Small Test Book"));
        assert_eq!(text.author.as_deref(), Some("Test Author"));
        assert_eq!(text.chapters.len(), 2);
        assert_eq!(text.chapters[0].title, "First");
        assert_eq!(text.chapters[1].title, "Section 2");
    }

    #[test]
    fn refuses_drm_and_non_epub_input() {
        let drm = build_epub(&[
            ("META-INF/container.xml", "<container/>"),
            (
                "META-INF/encryption.xml",
                r#"<encryption><EncryptedData><CipherData><CipherReference URI="OEBPS/ch1.xhtml"/></CipherData></EncryptedData></encryption>"#,
            ),
        ]);
        let err = extract(drm).err().unwrap();
        assert_eq!(err.code(), "unsupported");
        assert!(extract(b"not a zip".to_vec()).is_err());
    }

    #[test]
    fn path_resolution_stays_inside_the_archive() {
        assert_eq!(
            resolve_inside("OEBPS", "text/a.xhtml").as_deref(),
            Some("OEBPS/text/a.xhtml")
        );
        assert_eq!(
            resolve_inside("OEBPS/text", "../b.xhtml").as_deref(),
            Some("OEBPS/b.xhtml")
        );
        assert_eq!(resolve_inside("OEBPS", "../../etc/passwd"), None);
        assert_eq!(resolve_inside("OEBPS", "/abs.xhtml"), None);
        assert_eq!(resolve_inside("OEBPS", "https://example.com/x.xhtml"), None);
    }
}
