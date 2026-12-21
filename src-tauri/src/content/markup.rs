//! Minimal, defensive markup scanner for EPUB packaging files (container,
//! OPF) and chapter XHTML. It extracts text only: scripts, styles, remote
//! resources and markup are discarded, and nothing is ever rendered as HTML.
//! Malformed markup degrades to text instead of failing.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item<'a> {
    Open {
        name: String,
        attrs: HashMap<String, String>,
        self_closing: bool,
    },
    Close {
        name: String,
    },
    Text(&'a str),
}

/// Local part of a tag or attribute name, lower-cased ("dc:Title" → "title").
fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_ascii_lowercase()
}

fn parse_attrs(src: &str) -> HashMap<String, String> {
    let mut attrs = HashMap::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        if start == i {
            break;
        }
        let name = local(&src[start..i]);
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let vs = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                value = decode_entities(&src[vs..i]);
                i += 1;
            } else {
                let vs = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = decode_entities(&src[vs..i]);
            }
        }
        attrs.insert(name, value);
    }
    attrs
}

/// Split markup into tags and text. Comments, CDATA, doctype and processing
/// instructions are skipped.
pub fn scan(src: &str) -> Vec<Item<'_>> {
    let mut items = Vec::new();
    let mut rest = src;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            items.push(Item::Text(rest));
            break;
        };
        if lt > 0 {
            items.push(Item::Text(&rest[..lt]));
        }
        rest = &rest[lt..];
        let skip_to =
            |rest: &str, end: &str| rest.find(end).map(|p| p + end.len()).unwrap_or(rest.len());
        if rest.starts_with("<!--") {
            rest = &rest[skip_to(rest, "-->")..];
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            let end = rest.find("]]>").unwrap_or(rest.len());
            items.push(Item::Text(&rest[9..end]));
            rest = &rest[(end + 3).min(rest.len())..];
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            rest = &rest[skip_to(rest, ">")..];
            continue;
        }
        let Some(gt) = rest.find('>') else {
            break;
        };
        let inner = &rest[1..gt];
        rest = &rest[gt + 1..];
        if let Some(name) = inner.strip_prefix('/') {
            items.push(Item::Close {
                name: local(name.trim()),
            });
            continue;
        }
        let self_closing = inner.ends_with('/');
        let inner = inner.trim_end_matches('/');
        let name_end = inner
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(inner.len());
        items.push(Item::Open {
            name: local(&inner[..name_end]),
            attrs: parse_attrs(&inner[name_end..]),
            self_closing,
        });
    }
    items
}

fn named_entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "mdash" => "—",
        "ndash" => "–",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "hellip" => "…",
        "shy" => "",
        _ => return None,
    })
}

pub fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let Some(semi) = rest[..rest.len().min(12)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..semi];
        let decoded = if let Some(num) = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
        {
            u32::from_str_radix(num, 16)
                .ok()
                .and_then(char::from_u32)
                .map(String::from)
        } else if let Some(num) = entity.strip_prefix('#') {
            num.parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .map(String::from)
        } else {
            named_entity(entity).map(String::from)
        };
        match decoded {
            Some(d) => {
                out.push_str(&d);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

const BLOCK_TAGS: &[&str] = &[
    "p",
    "div",
    "br",
    "li",
    "blockquote",
    "section",
    "article",
    "tr",
    "dd",
    "dt",
    "pre",
    "hr",
    "figcaption",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "body",
    "td",
    "aside",
    "header",
    "footer",
];
const SKIP_TAGS: &[&str] = &[
    "script", "style", "head", "svg", "math", "nav", "template", "object", "iframe",
];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ExtractedText {
    pub heading: Option<String>,
    pub paragraphs: Vec<String>,
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Visible text of an (X)HTML document as paragraphs, plus its first heading.
pub fn extract_html(src: &str) -> ExtractedText {
    let mut out = ExtractedText::default();
    let mut skip_depth = 0usize;
    let mut buffer = String::new();
    let mut heading_buffer: Option<String> = None;
    let mut title: Option<String> = None;
    let mut in_title = false;

    let flush = |buffer: &mut String, out: &mut ExtractedText| {
        let text = collapse(&decode_entities(buffer));
        if !text.is_empty() {
            out.paragraphs.push(text);
        }
        buffer.clear();
    };

    for item in scan(src) {
        match item {
            Item::Open {
                name, self_closing, ..
            } => {
                if name == "title" {
                    in_title = !self_closing;
                    continue;
                }
                if SKIP_TAGS.contains(&name.as_str()) {
                    if !self_closing {
                        skip_depth += 1;
                    }
                    continue;
                }
                if BLOCK_TAGS.contains(&name.as_str()) {
                    flush(&mut buffer, &mut out);
                }
                if matches!(name.as_str(), "h1" | "h2" | "h3")
                    && out.heading.is_none()
                    && !self_closing
                {
                    heading_buffer = Some(String::new());
                }
            }
            Item::Close { name } => {
                if name == "title" {
                    in_title = false;
                    continue;
                }
                if SKIP_TAGS.contains(&name.as_str()) {
                    skip_depth = skip_depth.saturating_sub(1);
                    continue;
                }
                if matches!(name.as_str(), "h1" | "h2" | "h3")
                    && let Some(h) = heading_buffer.take()
                {
                    let h = collapse(&decode_entities(&h));
                    if !h.is_empty() {
                        out.heading = Some(h);
                        buffer.clear();
                        continue;
                    }
                }
                if BLOCK_TAGS.contains(&name.as_str()) {
                    flush(&mut buffer, &mut out);
                }
            }
            Item::Text(text) => {
                if in_title {
                    title.get_or_insert_with(String::new).push_str(text);
                } else if skip_depth == 0 {
                    if let Some(h) = heading_buffer.as_mut() {
                        h.push_str(text);
                    }
                    buffer.push_str(text);
                }
            }
        }
    }
    flush(&mut buffer, &mut out);
    if out.heading.is_none() {
        out.heading = title
            .map(|t| collapse(&decode_entities(&t)))
            .filter(|t| !t.is_empty());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_paragraphs_heading_and_drops_scripts() {
        let html = r#"<?xml version="1.0"?><!DOCTYPE html><html><head><title>T</title><style>p{}</style></head>
<body><h1>Chapter&#160;One</h1><p>It was a <em>bright</em> day &amp; cold.</p>
<script>alert('x')</script><p>Second<br/>line</p><!-- note --></body></html>"#;
        let text = extract_html(html);
        assert_eq!(text.heading.as_deref(), Some("Chapter One"));
        assert_eq!(
            text.paragraphs,
            vec!["It was a bright day & cold.", "Second", "line"]
        );
    }

    #[test]
    fn falls_back_to_title_and_tolerates_broken_markup() {
        let text =
            extract_html("<html><head><title>Part 2</title></head><body><p>Unclosed <b>bold");
        assert_eq!(text.heading.as_deref(), Some("Part 2"));
        assert_eq!(text.paragraphs, vec!["Unclosed bold"]);
    }

    #[test]
    fn reads_namespaced_attributes() {
        let items = scan(
            r#"<rootfile full-path="OEBPS/content.opf" media-type='application/oebps-package+xml'/>"#,
        );
        match &items[0] {
            Item::Open {
                name,
                attrs,
                self_closing,
            } => {
                assert_eq!(name, "rootfile");
                assert_eq!(attrs["full-path"], "OEBPS/content.opf");
                assert!(self_closing);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            decode_entities("a &unknown; b &#x2019; &lt;"),
            "a &unknown; b ’ <"
        );
    }
}
