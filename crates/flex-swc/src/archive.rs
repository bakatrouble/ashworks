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
            ArchiveError::Unreadable(message) => write!(f, "unable to read files: {message}"),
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
        let mut entries = HashMap::new();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i)?;
            if f.is_dir() {
                continue;
            }
            let name = f.name().to_string();
            // ASI Unix extra blocks carry an embedded CRC the reference
            // verifies on read (`AsiExtraField.parseFromLocalFileData` →
            // `BadCRC`, wrapped in `FilesNotRead` by
            // `SwcDynamicArchive.load`).
            let extra: Vec<u8> = f.extra_data().unwrap_or(&[]).to_vec();
            // `u64` → `usize` is exact on 64-bit targets; on 32-bit a
            // huge entry falls back to a growing buffer instead of
            // truncating the reservation.
            let mut bytes = Vec::with_capacity(usize::try_from(f.size()).unwrap_or(0));
            f.read_to_end(&mut bytes)?;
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
