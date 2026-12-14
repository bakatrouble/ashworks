//! SWC archive inspection/diff, built on `flex-swc`'s public archive
//! reader (`SwcArchive` + catalog parse) and this crate's SWF model
//! for `library.swf` payloads. No ZIP logic is duplicated for
//! content: `flex-swc` validates and reads every entry. The one
//! thing its API does not expose is per-entry compression metadata
//! (`SwcArchive.entries` is a bare `name -> bytes` map), so entry
//! compressed sizes/methods are supplemented from the `zip` crate's
//! central-directory enumeration — see `zip_entry_meta`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::Cursor;
use std::path::Path;

use flex_swc::{SwcArchive, SwcCatalog};

use crate::diff::{DiffReport, diff_swfs};
use crate::error::Error;
use crate::model::{ParsedSwf, parse_bytes};
use crate::swc_catalog::catalog_divergence;

/// One archive entry with size facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwcEntryInfo {
    /// Entry name (`catalog.xml`, `library.swf`, …).
    pub name: String,
    /// Uncompressed size in bytes.
    pub size: usize,
    /// Compressed size in bytes (`None` when unavailable).
    pub compressed_size: Option<u64>,
    /// ZIP compression method (`Deflated`, `Stored`, `unknown`).
    pub compression: String,
}

/// One catalog library payload (`library.swf` by default).
#[derive(Clone, Debug, PartialEq)]
pub struct SwcLibraryInfo {
    /// Entry path as listed in the catalog (or by extension).
    pub path: String,
    /// Parsed SWF, when the payload parses.
    pub swf: Option<ParsedSwf>,
    /// Parse failure, when it does not.
    pub error: Option<String>,
}

/// A parsed SWC archive.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedSwc {
    /// Label from the caller (usually the file path).
    pub label: String,
    /// Input length in bytes.
    pub file_length: usize,
    /// Archive entries in sorted-name order.
    pub entries: Vec<SwcEntryInfo>,
    /// Raw `catalog.xml` text (lossy UTF-8), when the entry exists.
    pub catalog_xml: Option<String>,
    /// Parsed `catalog.xml`, when it parses.
    pub catalog: Option<SwcCatalog>,
    /// Catalog parse failure, when it does not.
    pub catalog_error: Option<String>,
    /// Library payloads (catalog libraries, else `*.swf` entries).
    pub libraries: Vec<SwcLibraryInfo>,
}

impl ParsedSwc {
    /// Entry lookup by name.
    #[must_use]
    pub fn entry(&self, name: &str) -> Option<&SwcEntryInfo> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// Library lookup by path.
    #[must_use]
    pub fn library(&self, path: &str) -> Option<&SwcLibraryInfo> {
        self.libraries.iter().find(|l| l.path == path)
    }
}

/// Raw bytes of one entry of a `.swc` archive on disk; `None` when the
/// archive is unreadable or the entry is absent.
#[must_use]
pub fn swc_entry_bytes(path: &Path, name: &str) -> Option<Vec<u8>> {
    SwcArchive::open(path).ok()?.entries.remove(name)
}

/// Read and parse a SWC file.
pub fn parse_swc_file(path: &Path) -> Result<ParsedSwc, Error> {
    let bytes = fs::read(path)?;
    parse_swc_bytes(&bytes, &path.to_string_lossy())
}

/// Parse SWC bytes held in memory. Never panics on malformed input;
/// a malformed catalog or library payload is recorded, not fatal —
/// only an unreadable archive (not a ZIP / limit breach) is `Err`.
pub fn parse_swc_bytes(input: &[u8], label: &str) -> Result<ParsedSwc, Error> {
    let archive = SwcArchive::from_reader(Cursor::new(input), label.to_owned())
        .map_err(|e| Error::Swc(e.to_string()))?;
    let meta = zip_entry_meta(input);
    let mut entries: Vec<SwcEntryInfo> = archive
        .entry_names()
        .iter()
        .map(|name| {
            let (compressed_size, compression) = meta
                .get(*name)
                .map_or((None, "unknown".to_owned()), |(size, method)| {
                    (Some(*size), method.clone())
                });
            SwcEntryInfo {
                name: (*name).to_owned(),
                size: archive.entries.get(*name).map_or(0, Vec::len),
                compressed_size,
                compression,
            }
        })
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    let (catalog, catalog_error) = match archive.parse_catalog() {
        Ok(catalog) => (Some(catalog), None),
        Err(e) => (None, Some(e.to_string())),
    };
    let catalog_xml = archive
        .catalog_bytes()
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned());
    let library_paths = library_paths(&archive, catalog.as_ref());
    let libraries = library_paths
        .iter()
        .map(|path| library_info(&archive, path))
        .collect();
    Ok(ParsedSwc {
        label: label.to_owned(),
        file_length: input.len(),
        entries,
        catalog_xml,
        catalog,
        catalog_error,
        libraries,
    })
}

fn library_paths(archive: &SwcArchive, catalog: Option<&SwcCatalog>) -> Vec<String> {
    if let Some(catalog) = catalog {
        let mut paths: Vec<String> = catalog.libraries.keys().cloned().collect();
        paths.sort_unstable();
        return paths;
    }
    let mut paths: Vec<String> = archive
        .entry_names()
        .iter()
        .filter(|name| {
            name.get(name.len().saturating_sub(4)..)
                .is_some_and(|ext| ext.eq_ignore_ascii_case(".swf"))
        })
        .map(|name| (*name).to_owned())
        .collect();
    paths.sort_unstable();
    paths
}

fn library_info(archive: &SwcArchive, path: &str) -> SwcLibraryInfo {
    match archive.library_bytes(path) {
        None => SwcLibraryInfo {
            path: path.to_owned(),
            swf: None,
            error: Some(format!("missing entry {path}")),
        },
        Some(bytes) => match parse_bytes(bytes) {
            Ok(swf) => SwcLibraryInfo {
                path: path.to_owned(),
                swf: Some(swf),
                error: None,
            },
            Err(e) => SwcLibraryInfo {
                path: path.to_owned(),
                swf: None,
                error: Some(e.to_string()),
            },
        },
    }
}

/// Compression metadata per entry name from the ZIP central
/// directory. Supplements `flex-swc` (which does not expose it);
/// empty when the enumeration fails for any reason.
fn zip_entry_meta(input: &[u8]) -> HashMap<String, (u64, String)> {
    let mut out = HashMap::new();
    let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(input)) else {
        return out;
    };
    for i in 0..zip.len() {
        let Ok(file) = zip.by_index(i) else {
            continue;
        };
        if file.is_dir() {
            continue;
        }
        let Ok(name) = file.name() else {
            continue;
        };
        out.insert(
            name.to_string(),
            (file.compressed_size(), format!("{:?}", file.compression())),
        );
    }
    out
}

/// Per-library diff outcome.
#[derive(Clone, Debug, PartialEq)]
pub enum LibraryDiffKind {
    /// Both sides parse and are semantically equal.
    Equal,
    /// Both sides parse and differ (embedded SWF diff report).
    Different(Box<DiffReport>),
    /// Present only on side a.
    MissingSecond,
    /// Present only on side b.
    MissingFirst,
    /// Side a payload does not parse.
    ParseFailedFirst(String),
    /// Side b payload does not parse.
    ParseFailedSecond(String),
    /// Both payloads fail to parse (errors recorded).
    ParseFailedBoth(String, String),
}

/// Diff outcome for one library path.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryDiff {
    /// Library entry path.
    pub path: String,
    /// Outcome kind.
    pub kind: LibraryDiffKind,
}

impl LibraryDiff {
    /// True when both sides parse and are semantically equal.
    #[must_use]
    pub const fn is_equal(&self) -> bool {
        matches!(self.kind, LibraryDiffKind::Equal)
    }
}

/// Full SWC diff report.
#[derive(Clone, Debug, PartialEq)]
pub struct SwcDiffReport {
    /// Side-a label.
    pub a_label: String,
    /// Side-b label.
    pub b_label: String,
    /// Side-a entry count.
    pub a_entries: usize,
    /// Side-b entry count.
    pub b_entries: usize,
    /// Side-a library count.
    pub a_libraries: usize,
    /// Side-b library count.
    pub b_libraries: usize,
    /// True when catalog, other entries, and all libraries match.
    pub equal: bool,
    /// First catalog divergence, when present.
    pub catalog_divergence: Option<String>,
    /// First non-catalog/non-library entry divergence.
    pub entry_divergence: Option<String>,
    /// Per-library diffs (union of paths, sorted).
    pub libraries: Vec<LibraryDiff>,
}

/// Diff two parsed SWCs.
#[must_use]
pub fn diff_parsed_swcs(a: &ParsedSwc, b: &ParsedSwc) -> SwcDiffReport {
    let catalog_divergence = catalog_divergence(a, b);
    let entry_divergence = entries_divergence(a, b);
    let libraries = library_diffs(a, b);
    let equal = catalog_divergence.is_none()
        && entry_divergence.is_none()
        && libraries.iter().all(LibraryDiff::is_equal);
    SwcDiffReport {
        a_label: a.label.clone(),
        b_label: b.label.clone(),
        a_entries: a.entries.len(),
        b_entries: b.entries.len(),
        a_libraries: a.libraries.len(),
        b_libraries: b.libraries.len(),
        equal,
        catalog_divergence,
        entry_divergence,
        libraries,
    }
}

/// Diff two SWC byte strings.
pub fn diff_swc_bytes(a: &[u8], b: &[u8]) -> Result<SwcDiffReport, Error> {
    let parsed_a = parse_swc_bytes(a, "a")?;
    let parsed_b = parse_swc_bytes(b, "b")?;
    Ok(diff_parsed_swcs(&parsed_a, &parsed_b))
}

/// Diff two SWC files.
pub fn diff_swc_files(path_a: &Path, path_b: &Path) -> Result<SwcDiffReport, Error> {
    let bytes_a = fs::read(path_a)?;
    let bytes_b = fs::read(path_b)?;
    let parsed_a = parse_swc_bytes(&bytes_a, &path_a.to_string_lossy())?;
    let parsed_b = parse_swc_bytes(&bytes_b, &path_b.to_string_lossy())?;
    Ok(diff_parsed_swcs(&parsed_a, &parsed_b))
}

fn library_diffs(a: &ParsedSwc, b: &ParsedSwc) -> Vec<LibraryDiff> {
    let mut paths: BTreeSet<String> = BTreeSet::new();
    for lib in a.libraries.iter().chain(b.libraries.iter()) {
        paths.insert(lib.path.clone());
    }
    paths
        .into_iter()
        .map(|path| library_diff(&path, a.library(&path), b.library(&path)))
        .collect()
}

fn library_diff(
    path: &str,
    first: Option<&SwcLibraryInfo>,
    second: Option<&SwcLibraryInfo>,
) -> LibraryDiff {
    let kind = match (first, second) {
        (None, None) => LibraryDiffKind::Equal, // unreachable: paths are the union
        (Some(_), None) => LibraryDiffKind::MissingSecond,
        (None, Some(_)) => LibraryDiffKind::MissingFirst,
        (Some(x), Some(y)) => library_pair_diff(x, y),
    };
    LibraryDiff {
        path: path.to_owned(),
        kind,
    }
}

fn library_pair_diff(x: &SwcLibraryInfo, y: &SwcLibraryInfo) -> LibraryDiffKind {
    match (&x.swf, &y.swf) {
        (Some(swf_a), Some(swf_b)) => {
            let report = diff_swfs(swf_a, swf_b);
            if report.equal {
                LibraryDiffKind::Equal
            } else {
                LibraryDiffKind::Different(Box::new(report))
            }
        }
        (None, Some(_)) => LibraryDiffKind::ParseFailedFirst(
            x.error.clone().unwrap_or_else(|| "unknown".to_owned()),
        ),
        (Some(_), None) => LibraryDiffKind::ParseFailedSecond(
            y.error.clone().unwrap_or_else(|| "unknown".to_owned()),
        ),
        (None, None) => LibraryDiffKind::ParseFailedBoth(
            x.error.clone().unwrap_or_else(|| "unknown".to_owned()),
            y.error.clone().unwrap_or_else(|| "unknown".to_owned()),
        ),
    }
}

fn entries_divergence(a: &ParsedSwc, b: &ParsedSwc) -> Option<String> {
    let skip: BTreeSet<&str> = a
        .libraries
        .iter()
        .chain(b.libraries.iter())
        .map(|l| l.path.as_str())
        .chain(std::iter::once(flex_swc::CATALOG_XML))
        .collect();
    let map_a: BTreeMap<&str, usize> = a
        .entries
        .iter()
        .filter(|e| !skip.contains(e.name.as_str()))
        .map(|e| (e.name.as_str(), e.size))
        .collect();
    let map_b: BTreeMap<&str, usize> = b
        .entries
        .iter()
        .filter(|e| !skip.contains(e.name.as_str()))
        .map(|e| (e.name.as_str(), e.size))
        .collect();
    let names: BTreeSet<&str> = map_a.keys().chain(map_b.keys()).copied().collect();
    for name in names {
        match (map_a.get(name), map_b.get(name)) {
            (Some(size_a), Some(size_b)) if size_a == size_b => {}
            (Some(size_a), Some(size_b)) => {
                return Some(format!("entries[{name}] field=size a={size_a} b={size_b}"));
            }
            (Some(size_a), None) => {
                return Some(format!("entries[{name}] missing_in_b a_size={size_a}"));
            }
            (None, Some(size_b)) => {
                return Some(format!("entries[{name}] missing_in_a b_size={size_b}"));
            }
            (None, None) => {}
        }
    }
    None
}
