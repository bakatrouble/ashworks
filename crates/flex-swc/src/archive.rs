//! ZIP-backed SWC archive — port of `SwcArchive` / `SwcDynamicArchive` /
//! `SwcLazyReadArchive` (read side only).
//!
//! A SWC is a ZIP holding at minimum `catalog.xml` (+ usually
//! `library.swf`). `SwcArchive::open` loads entries into memory (lazy
//! per-entry reads are future work); `parse_catalog` and
//! `verify_library_swf` are the spike read path.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use crate::catalog::{parse_catalog_xml, CatalogError};
use crate::types::SwcCatalog;

pub const CATALOG_XML: &str = "catalog.xml";
pub const LIBRARY_SWF: &str = "library.swf";

/// Maximum ZIP entries accepted from an untrusted SWC (SDK libraries carry
/// at most ~59; 4096 leaves generous headroom while bounding the
/// central-directory walk).
pub const MAX_ENTRIES: usize = 4096;
/// Maximum uncompressed size of one entry (SDK max is ~1.3 MiB;
/// 64 MiB leaves ~50× headroom).
pub const MAX_ENTRY_LEN: u64 = 64 * 1024 * 1024;
/// Maximum total uncompressed size across entries (SDK max is ~2 MiB;
/// 256 MiB bounds the in-memory archive while rejecting zip-bomb ratios
/// of many individually-legal entries).
pub const MAX_TOTAL_LEN: u64 = 256 * 1024 * 1024;

/// Archive open failure.
#[derive(Debug)]
pub enum ArchiveError {
    Io(std::io::Error),
    Zip(zip::result::ZipError),
    /// Not a ZIP at all (`SwcException.NotASwcFile`: `{location} is not a
    /// SWC file.`). The location is the path as passed to `open`.
    NotASwc(String),
    /// Any other read fault (`SwcException.FilesNotRead`: `unable to read
    /// files: {message}`), including tiny files Java's `ZipFile` cannot
    /// even seek (`Negative seek offset`) and ASI CRC mismatches.
    Unreadable(String),
    CatalogMissing,
    CatalogNotUtf8(std::string::FromUtf8Error),
    Catalog(CatalogError),
    /// An entry, the entry count, or the total uncompressed size exceeded
    /// the archive limits (zip-bomb shape) — rejected before allocating
    /// the declared size.
    TooLarge(String),
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Reference-shaped messages (`SwcException_en.properties`):
        // `NotASwcFile= ${location} is not a SWC file.`,
        // `FilesNotRead= unable to read files: ${message}`,
        // `CatalogNotFound= could not find catalog.xml within the SWC.`
        // Catalog faults pass through (`NoElementValue`,
        // `UnknownElementInCatalog`, SAX text).
        match self {
            ArchiveError::Io(e) => write!(f, "unable to read files: {e}"),
            ArchiveError::Zip(e) => write!(f, "unable to read files: {e}"),
            ArchiveError::NotASwc(location) => write!(f, "{location} is not a SWC file."),
            ArchiveError::Unreadable(message) | ArchiveError::TooLarge(message) => {
                write!(f, "unable to read files: {message}")
            }
            ArchiveError::CatalogMissing => {
                write!(f, "could not find catalog.xml within the SWC.")
            }
            ArchiveError::CatalogNotUtf8(e) => write!(f, "unable to read files: {e}"),
            ArchiveError::Catalog(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ArchiveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ArchiveError::Io(e) => Some(e),
            ArchiveError::Catalog(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for ArchiveError {
    fn from(e: std::io::Error) -> Self {
        ArchiveError::Io(e)
    }
}

impl From<zip::result::ZipError> for ArchiveError {
    fn from(e: zip::result::ZipError) -> Self {
        ArchiveError::Zip(e)
    }
}

/// In-memory view of one `.swc` ZIP.
#[derive(Debug, Default)]
pub struct SwcArchive {
    pub location: String,
    pub entries: HashMap<String, Vec<u8>>,
}

impl SwcArchive {
    /// Open a `.swc` file from disk.
    pub fn open(path: &Path) -> Result<Self, ArchiveError> {
        // Files shorter than the ZIP end-of-central-directory record (22
        // bytes) cannot be sought by Java's `ZipFile` either (`Negative
        // seek offset`, wrapped in `FilesNotRead`); no valid ZIP is that
        // small, so this general rule reproduces the reference fault.
        let size = std::fs::metadata(path).map_or(u64::MAX, |m| m.len());
        if size < 22 {
            return Err(ArchiveError::Unreadable("Negative seek offset".to_string()));
        }
        let file = std::fs::File::open(path)?;
        Self::from_reader(file, path.to_string_lossy().into_owned())
    }

    /// Read a `.swc` from any reader (tests build fixtures this way).
    pub fn from_reader<R: Read + std::io::Seek>(
        reader: R,
        location: String,
    ) -> Result<Self, ArchiveError> {
        let mut zip = match zip::ZipArchive::new(reader) {
            Ok(zip) => zip,
            Err(zip::result::ZipError::InvalidArchive(_)) => {
                return Err(ArchiveError::NotASwc(location));
            }
            Err(other) => return Err(ArchiveError::Zip(other)),
        };
        if zip.len() > MAX_ENTRIES {
            return Err(ArchiveError::TooLarge(format!(
                "too many entries: {} over limit {MAX_ENTRIES}",
                zip.len()
            )));
        }
        let mut entries = HashMap::new();
        let mut total: u64 = 0;
        let mut actual_total: u64 = 0;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i)?;
            if f.is_dir() {
                continue;
            }
            let name = f.name().to_string();
            // Reject oversized entries from their declared size before
            // reserving or reading (a corrupt central directory can claim
            // exabytes for a few compressed bytes).
            let declared = f.size();
            if declared > MAX_ENTRY_LEN {
                return Err(ArchiveError::TooLarge(format!(
                    "entry {name} too large: {declared} bytes over limit {MAX_ENTRY_LEN}"
                )));
            }
            total = total.checked_add(declared).ok_or_else(|| {
                ArchiveError::TooLarge("total uncompressed size overflow".to_string())
            })?;
            if total > MAX_TOTAL_LEN {
                return Err(ArchiveError::TooLarge(format!(
                    "total uncompressed size over limit {MAX_TOTAL_LEN}"
                )));
            }
            // ASI Unix extra blocks carry an embedded CRC the reference
            // verifies on read (`AsiExtraField.parseFromLocalFileData` →
            // `BadCRC`, wrapped in `FilesNotRead` by
            // `SwcDynamicArchive.load`).
            let extra: Vec<u8> = f.extra_data().unwrap_or(&[]).to_vec();
            // Read through the absolute per-entry cap (+1 sentinel) so the
            // ZIP reader still reaches entry EOF (CRC validation) on
            // honest sizes, while a lying central directory cannot grow
            // the buffer past the cap.
            let cap = usize::try_from(declared.min(MAX_ENTRY_LEN)).unwrap_or(usize::MAX);
            let mut bytes = Vec::with_capacity(cap);
            f.by_ref().take(MAX_ENTRY_LEN + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 > MAX_ENTRY_LEN {
                return Err(ArchiveError::TooLarge(format!(
                    "entry {name} too large: over limit {MAX_ENTRY_LEN}"
                )));
            }
            actual_total += bytes.len() as u64;
            if actual_total > MAX_TOTAL_LEN {
                return Err(ArchiveError::TooLarge(format!(
                    "total uncompressed size over limit {MAX_TOTAL_LEN}"
                )));
            }
            if let Some(bad) = crate::asi::validate_extra(&extra) {
                return Err(ArchiveError::Unreadable(bad.to_string()));
            }
            entries.insert(name, bytes);
        }
        Ok(SwcArchive { location, entries })
    }

    /// Raw bytes of `catalog.xml`, if present.
    pub fn catalog_bytes(&self) -> Option<&[u8]> {
        self.entries.get(CATALOG_XML).map(Vec::as_slice)
    }

    /// Raw bytes of a library payload (default `library.swf`).
    pub fn library_bytes(&self, path: &str) -> Option<&[u8]> {
        self.entries.get(path).map(Vec::as_slice)
    }

    /// Sorted entry names (for reports/tests).
    pub fn entry_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.entries.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    /// Parse the embedded `catalog.xml` (mirrors `Swc.read()`).
    pub fn parse_catalog(&self) -> Result<SwcCatalog, ArchiveError> {
        let bytes = self.catalog_bytes().ok_or(ArchiveError::CatalogMissing)?;
        // Java's SAX parser faults on an empty stream (`Premature end of
        // file.`); quick-xml would return an empty catalog instead.
        if bytes.iter().all(u8::is_ascii_whitespace) {
            return Err(ArchiveError::Catalog(crate::catalog::CatalogError::Xml(
                "Premature end of file.".to_string(),
            )));
        }
        let text = String::from_utf8(bytes.to_vec()).map_err(ArchiveError::CatalogNotUtf8)?;
        parse_catalog_xml(&text).map_err(ArchiveError::Catalog)
    }

    /// Fully load + parse the embedded `library.swf` through Ruffle `swf`
    /// (mirrors `SwcLibrary.parse()` running `TagDecoder`/`MovieDecoder`).
    /// Non-SWF payloads fail here with [`LibraryError::BadHeader`].
    pub fn verify_library_swf(
        &self,
        path: &str,
    ) -> Result<flex_swf::roundtrip::RoundTripMemory, LibraryError> {
        let bytes = self
            .library_bytes(path)
            .ok_or_else(|| LibraryError::Missing {
                path: path.to_string(),
            })?;
        flex_swf::roundtrip::roundtrip_bytes(
            bytes,
            &flex_swf::roundtrip::RoundTripOptions::default(),
        )
        .map_err(|e| LibraryError::BadHeader {
            path: path.to_string(),
            msg: e.to_string(),
        })
    }
}

/// `library.swf` verification failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryError {
    Missing { path: String },
    BadHeader { path: String, msg: String },
}

impl std::fmt::Display for LibraryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LibraryError::Missing { path } => write!(f, "swc missing {path}"),
            LibraryError::BadHeader { path, msg } => {
                write!(f, "swc {path} has bad swf header: {msg}")
            }
        }
    }
}

impl std::error::Error for LibraryError {}
