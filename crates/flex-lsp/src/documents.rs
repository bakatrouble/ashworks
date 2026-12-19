//! Open-document store and text synchronization.
//!
//! Documents are keyed by URI in a `BTreeMap`, so iteration (the
//! sibling set fed to the semantic checker) is in URI order and
//! diagnostics are deterministic. `didChange` supports both sync
//! kinds the server advertises: full replacement (a change with
//! no `range`) and incremental range edits (positions in the
//! negotiated encoding, converted through the current text).
//! A change whose range does not resolve against the current text
//! is skipped rather than spliced at a guessed offset; later
//! changes in the same notification still apply, in order.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::positions::{self, LspPosition};

/// Which diagnostics pipeline a document feeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    /// `.as` — `asc-frontend` parse + semantic check.
    ActionScript,
    /// `.mxml` — `flex-mxml` parse.
    Mxml,
    /// Anything else: stored, never diagnosed in slice 1.
    Other,
}

/// One open text document.
#[derive(Debug, Clone)]
pub struct Document {
    /// Document URI as sent by the client (the map key).
    pub uri: String,
    /// `languageId` from `didOpen` (may be empty).
    pub language_id: String,
    /// `version` from the last sync notification, when sent.
    pub version: Option<i64>,
    /// Full current text.
    pub text: String,
    /// Filesystem path handed to the compiler frontends, derived
    /// from `uri` once at open (see [`uri_to_path`]).
    pub path: String,
}

impl Document {
    /// Build a document from a `didOpen` text-document item.
    #[must_use]
    pub fn new(uri: String, language_id: String, version: Option<i64>, text: String) -> Self {
        let path = uri_to_path(&uri);
        Self {
            uri,
            language_id,
            version,
            text,
            path,
        }
    }

    /// Diagnostics pipeline for this document.
    #[must_use]
    pub fn kind(&self) -> DocumentKind {
        kind_for(&self.uri, &self.language_id)
    }
}

/// Open documents by URI, in URI order.
pub type DocumentStore = BTreeMap<String, Document>;

/// [`flex_source::SourceProvider`] view over a [`DocumentStore`]
/// (FLEX-332): the open-document store *is* the in-memory source
/// set for the navigation resolver, keyed by each document's
/// compiler path ([`Document::path`]). `load` clones the open
/// text (unsaved-buffer truth, never the disk copy).
pub struct StoreProvider<'a> {
    store: &'a DocumentStore,
}

impl<'a> StoreProvider<'a> {
    /// Provider view over `store` (borrowed for one resolver build).
    #[must_use]
    pub fn new(store: &'a DocumentStore) -> Self {
        Self { store }
    }
}

impl flex_source::SourceProvider for StoreProvider<'_> {
    fn load(&self, path: &str) -> Result<String, std::io::Error> {
        self.store
            .values()
            .find(|doc| doc.path == path)
            .map(|doc| doc.text.clone())
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "File not found"))
    }

    fn is_file(&self, path: &str) -> bool {
        self.store.values().any(|doc| doc.path == path)
    }
}

/// Classify a document by URI extension, falling back to
/// `languageId`. Extensions compare case-insensitively.
#[must_use]
pub fn kind_for(uri: &str, language_id: &str) -> DocumentKind {
    let lower_uri = uri.to_ascii_lowercase();
    match lower_uri.rsplit('.').next() {
        Some("as") => return DocumentKind::ActionScript,
        Some("mxml") => return DocumentKind::Mxml,
        _ => {}
    }
    match language_id.to_ascii_lowercase().as_str() {
        "actionscript3" | "as3" | "actionscript" => DocumentKind::ActionScript,
        "mxml" => DocumentKind::Mxml,
        _ => DocumentKind::Other,
    }
}

/// Filesystem path for frontend diagnostics: `file://` URIs lose
/// the scheme and percent-decode; any other URI passes through
/// verbatim (it only ever serves as a diagnostic label then).
#[must_use]
pub fn uri_to_path(uri: &str) -> String {
    let Some(rest) = uri.strip_prefix("file://") else {
        return uri.to_string();
    };
    let mut bytes: Vec<u8> = Vec::with_capacity(rest.len());
    let raw = rest.as_bytes();
    let mut index = 0;
    while index < raw.len() {
        if raw[index] == b'%'
            && let Some(&hi) = raw.get(index + 1)
            && let Some(&lo) = raw.get(index + 2)
            && let (Some(hi), Some(lo)) = (hex_value(hi), hex_value(lo))
        {
            bytes.push((hi << 4) | lo);
            index += 3;
        } else {
            bytes.push(raw[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Apply every change in a `didChange` `contentChanges` array to
/// `text`, in order, returning the new text. Changes that do not
/// parse or whose range does not resolve are skipped.
#[must_use]
pub fn apply_content_changes(
    text: &str,
    changes: &[Value],
    encoding: positions::PositionEncoding,
) -> String {
    let mut current = text.to_string();
    for change in changes {
        if let Some(next) = apply_one_change(&current, change, encoding) {
            current = next;
        }
    }
    current
}

fn apply_one_change(
    text: &str,
    change: &Value,
    encoding: positions::PositionEncoding,
) -> Option<String> {
    let replacement = change.get("text")?.as_str()?;
    let Some(range) = change.get("range") else {
        return Some(replacement.to_string());
    };
    let start = parse_position(range.get("start")?)?;
    let end = parse_position(range.get("end")?)?;
    let start_offset = positions::position_to_offset(text, start, encoding)?;
    let end_offset = positions::position_to_offset(text, end, encoding)?;
    if start_offset > end_offset {
        return None;
    }
    let mut next =
        String::with_capacity(text.len() - (end_offset - start_offset) + replacement.len());
    next.push_str(&text[..start_offset]);
    next.push_str(replacement);
    next.push_str(&text[end_offset..]);
    Some(next)
}

/// Whether `initialize` params advertised
/// `hierarchicalDocumentSymbolSupport` (absent = flat).
pub(crate) fn hierarchical_document_symbols(params: &Value) -> bool {
    params
        .get("capabilities")
        .and_then(|caps| caps.get("textDocument"))
        .and_then(|doc| doc.get("documentSymbol"))
        .and_then(|sym| sym.get("hierarchicalDocumentSymbolSupport"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// `textDocument.uri` of a request's params, when present.
pub(crate) fn text_document_uri(params: &Value) -> Option<String> {
    params
        .get("textDocument")
        .and_then(|doc| doc.get("uri"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// `(textDocument.uri, position)` of a text-position request's
/// params, when both parse.
pub(crate) fn text_position(params: &Value) -> Option<(String, LspPosition)> {
    let uri = text_document_uri(params)?;
    let position = params.get("position").and_then(parse_position)?;
    Some((uri, position))
}

pub(crate) fn parse_position(value: &Value) -> Option<LspPosition> {
    let line = u32::try_from(value.get("line")?.as_u64()?).ok()?;
    let character = u32::try_from(value.get("character")?.as_u64()?).ok()?;
    Some(LspPosition::new(line, character))
}
