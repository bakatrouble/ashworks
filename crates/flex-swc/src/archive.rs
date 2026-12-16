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

use crate::catalog::{CatalogError, parse_catalog_xml};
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
///
/// Reference-shaped messages (`SwcException_en.properties`):
/// `NotASwcFile= ${location} is not a SWC file.`,
/// `FilesNotRead= unable to read files: ${message}`,
/// `CatalogNotFound= could not find catalog.xml within the SWC.`
/// Catalog faults pass through (`NoElementValue`,
/// `UnknownElementInCatalog`, SAX text).
#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("unable to read files: {0}")]
    Io(#[from] std::io::Error),
    #[error("unable to read files: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// Not a ZIP at all (`SwcException.NotASwcFile`: `{location} is not a
    /// SWC file.`). The location is the path as passed to `open`.
    #[error("{0} is not a SWC file.")]
    NotASwc(String),
    /// Any other read fault (`SwcException.FilesNotRead`: `unable to read
    /// files: {message}`), including tiny files Java's `ZipFile` cannot
    /// even seek (`Negative seek offset`) and ASI CRC mismatches.
    #[error("unable to read files: {0}")]
    Unreadable(String),
    #[error("could not find catalog.xml within the SWC.")]
    CatalogMissing,
    #[error("unable to read files: {0}")]
    CatalogNotUtf8(std::string::FromUtf8Error),
    #[error("{0}")]
    Catalog(#[source] CatalogError),
    /// An entry, the entry count, or the total uncompressed size exceeded
    /// the archive limits (zip-bomb shape) — rejected before allocating
    /// the declared size.
    #[error("unable to read files: {0}")]
    TooLarge(String),
}

/// In-memory view of one `.swc` ZIP.
#[derive(Debug, Default, Clone)]
pub struct SwcArchive {
    pub location: String,
    pub entries: HashMap<String, Vec<u8>>,
    /// Entry names in central-directory order (first occurrence wins),
    /// directory entries included. The Java `SwcDynamicArchive` keeps
    /// this order as the insertion sequence of its files `HashMap`
    /// (`SwcDynamicArchive.java:82-97` load walk), which the export
    /// path (`Swc.save`/`CatalogWriter`) iterates — see
    /// [`crate::write::export`]. Empty for archives built in memory.
    pub entry_order: Vec<String>,
    /// Raw packed DOS date/time per entry name (central directory),
    /// for the same export round-trip.
    pub dos_times: HashMap<String, u32>,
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

    /// Read a `.swc` from any seekable reader.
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
        let mut entry_order: Vec<String> = Vec::new();
        let mut dos_times: HashMap<String, u32> = HashMap::new();
        let mut total: u64 = 0;
        let mut actual_total: u64 = 0;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i)?;
            let name = f.name()?.to_string();
            if !dos_times.contains_key(&name) {
                entry_order.push(name.clone());
                // `None` on out-of-range DOS fields (the flex reader
                // is lenient there); the zip default (1980-01-01)
                // stands in for the epoch the Java Calendar builds.
                let dos_t = f.last_modified().unwrap_or_default();
                dos_times.insert(name.clone(), pack_dos_time(dos_t));
            }
            if f.is_dir() {
                continue;
            }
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
            let extra: Vec<u8> = f.extra_data().unwrap_or_default();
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
        Ok(SwcArchive {
            location,
            entries,
            entry_order,
            dos_times,
        })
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

/// Pack a `zip` crate date/time into the raw DOS field layout
/// (`year-1980` in bits 25..32, month 21..25, day 16..21, hour
/// 11..16, minute 5..11, second/2 in bits 0..5) the way the flex
/// `ZipFile` central-directory reader stores it
/// (`flex2.compiler.swc.zip.ZipFile.java:255`).
fn pack_dos_time(t: zip::DateTime) -> u32 {
    let year = u32::from(t.year().saturating_sub(1980));
    ((year & 0x7f) << 25)
        | (u32::from(t.month()) << 21)
        | (u32::from(t.day()) << 16)
        | (u32::from(t.hour()) << 11)
        | (u32::from(t.minute()) << 5)
        | (u32::from(t.second() / 2))
}

/// `library.swf` verification failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LibraryError {
    #[error("swc missing {path}")]
    Missing { path: String },
    #[error("swc {path} has bad swf header: {msg}")]
    BadHeader { path: String, msg: String },
}
