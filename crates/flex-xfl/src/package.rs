//! XFL package access: `.fla`/`.xfl` zip archives and loose folders.
//!
//! Zip entries are read eagerly into memory (phase-0 spike scope;
//! phase 1 should stream). Folder packages read on demand and
//! reject `..`/absolute entry names.

use crate::error::XflError;
use crate::model::DomDocument;
use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

/// One package entry (inventory: name + uncompressed size).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageEntry {
    pub name: String,
    pub size: u64,
}

enum Backend {
    Zip(BTreeMap<String, Vec<u8>>),
    Folder(PathBuf),
}

/// An opened XFL package (zip archive or loose folder).
pub struct XflPackage {
    backend: Backend,
    /// Document package name (`<stem>_fla`) derived at open time
    /// from the package path (see [`XflPackage::document_package_name`]).
    document_package: String,
}

/// Normalize a zip entry name to the package-relative
/// `/`-joined form folder packages use: `\` → `/`, strip a
/// leading drive prefix (`C:/…` → `…`), then strip leading `/`
/// (absolute entries), then collapse repeated separators
/// (`LIBRARY//Widget.xml` → `LIBRARY/Widget.xml`, as folder
/// packages would read them). UNC prefixes beyond the leading
/// slashes (`server/share/…`) are left as-is — no package-relative
/// root is derivable from them.
fn normalize_zip_entry_name(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    let bytes = replaced.as_bytes();
    let driven = if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'/'
    {
        &replaced[3..]
    } else {
        &replaced[..]
    };
    driven
        .trim_start_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// Strip a trailing suffix, ASCII case-insensitively; returns
/// `name` unchanged when the suffix is absent.
fn strip_suffix_ci<'a>(name: &'a str, suffix: &str) -> &'a str {
    if name.len() >= suffix.len() && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
    {
        &name[..name.len() - suffix.len()]
    } else {
        name
    }
}

/// Derive the document package name from a package path: file
/// basename minus a trailing `.zip` archive suffix (archive
/// files only), then minus a trailing `.xfl`/`.fla` suffix
/// (suffix matching case-insensitive, stem case verbatim),
/// plus `_fla` — Animate's `<stem>_fla.MainTimeline` shape.
fn document_package_from_path(path: &Path) -> String {
    let base = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let unstripped_zip = if path.is_dir() {
        &base[..]
    } else {
        strip_suffix_ci(&base, ".zip")
    };
    let stem = strip_suffix_ci(unstripped_zip, ".xfl");
    let stem = if stem.len() == unstripped_zip.len() {
        strip_suffix_ci(stem, ".fla")
    } else {
        stem
    };
    format!("{stem}_fla")
}

/// Per-entry and cumulative decompression caps for ZIP packages.
/// Ingestion used to `read_to_end` every entry eagerly with no bound:
/// a highly compressed entry could allocate gigabytes before any
/// parsing. These caps leave ample headroom for real packages while
/// rejecting ZIP bombs before the allocation.
const MAX_ZIP_ENTRY_BYTES: u64 = 256 * 1024 * 1024;
const MAX_ZIP_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

/// Read one ZIP entry with declared- and actual-size bounds.
fn read_zip_entry_bounded<R: std::io::Read + ?Sized>(
    entry: &mut zip::read::ZipFile<'_, R>,
    limit: u64,
    name: &str,
) -> Result<Vec<u8>, XflError> {
    if entry.size() > limit {
        return Err(XflError::Parse(format!(
            "zip entry {name} declares {} bytes (limit {limit})",
            entry.size()
        )));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(entry.size()).unwrap_or(0));
    // `take(limit + 1)` also bounds a lying declared size: one extra
    // byte is enough to detect overflow without retaining it.
    (&mut *entry)
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(XflError::Parse(format!(
            "zip entry {name} expands past {limit} bytes"
        )));
    }
    Ok(bytes)
}

impl XflPackage {
    /// Open a package at `path`: a directory is a loose XFL folder,
    /// anything else is read as a zip archive (`.fla`/`.xfl`).
    pub fn open(path: &Path) -> Result<Self, XflError> {
        let document_package = document_package_from_path(path);
        if path.is_dir() {
            return Ok(Self {
                backend: Backend::Folder(path.to_path_buf()),
                document_package,
            });
        }
        let file = std::fs::File::open(path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        let mut files = BTreeMap::new();
        let mut total = 0u64;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            if entry.is_dir() {
                continue;
            }
            // Windows-created zips may use `\` separators and
            // absolute/drive-prefixed names (`C:\…`, `/…`); normalize
            // to package-relative `/` names so forward-slash reads
            // (parse paths, hrefs) resolve identically to folder
            // packages. On a name collision after normalization
            // the later entry wins.
            let name = normalize_zip_entry_name(&entry.name()?);
            let limit = MAX_ZIP_ENTRY_BYTES.min(MAX_ZIP_TOTAL_BYTES.saturating_sub(total));
            let bytes = read_zip_entry_bounded(&mut entry, limit, &name)?;
            total += bytes.len() as u64;
            files.insert(name, bytes);
        }
        Ok(Self {
            backend: Backend::Zip(files),
            document_package,
        })
    }

    /// Document package name (`<stem>_fla`) for the main
    /// timeline class (`<stem>_fla.MainTimeline`), derived from
    /// the opened package path: basename minus a trailing
    /// `.zip` archive suffix (archive files only) and a trailing
    /// `.xfl`/`.fla` suffix (suffix match case-insensitive,
    /// stem case verbatim), plus `_fla`.
    ///
    /// Derivation is a fallback: it matches paired dumps when the
    /// path preserves the authored `.fla` stem case, but an extracted
    /// folder's case may differ from the authored stem — drivers that
    /// hold the authored source name should prefer it as an explicit
    /// override (see timeline-integration-spec §8.3).
    #[must_use]
    pub fn document_package_name(&self) -> &str {
        &self.document_package
    }

    /// Inventory of every file entry, sorted by name.
    ///
    /// # Errors
    /// I/O failures while walking a folder package.
    pub fn entries(&self) -> Result<Vec<PackageEntry>, XflError> {
        match &self.backend {
            Backend::Zip(files) => Ok(files
                .iter()
                .map(|(name, bytes)| PackageEntry {
                    name: name.clone(),
                    size: bytes.len() as u64,
                })
                .collect()),
            Backend::Folder(root) => {
                let mut out = Vec::new();
                walk_folder(root, root, &mut out)?;
                out.sort_by(|a, b| a.name.cmp(&b.name));
                Ok(out)
            }
        }
    }

    /// Read one entry's bytes (`DOMDocument.xml`, `LIBRARY/<path>.xml`, …).
    ///
    /// Lookup is exact-case first; on a miss it falls back to a
    /// case-insensitive (ASCII-folded) match over entry names,
    /// identically for folder and zip backends — authored XFL
    /// hrefs are case-exact, but rezipped/extracted packages may
    /// differ in case (e.g. `library/` vs `LIBRARY/`). When
    /// several entries fold-equal the requested name, the
    /// lexicographically smallest entry name wins (exact case, when
    /// present, always wins by the first lookup).
    ///
    /// # Errors
    /// [`XflError::MissingEntry`] when absent, I/O error otherwise.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, XflError> {
        match &self.backend {
            Backend::Zip(files) => {
                for cand in [name.to_string(), format!("LIBRARY/{name}")] {
                    let hit = files.get(&cand).or_else(|| {
                        files
                            .keys()
                            .find(|k| k.eq_ignore_ascii_case(&cand))
                            .and_then(|k| files.get(k))
                    });
                    if let Some(bytes) = hit {
                        return Ok(bytes.clone());
                    }
                }
                Err(XflError::MissingEntry(name.to_string()))
            }
            Backend::Folder(root) => {
                let rel = Path::new(name);
                if rel.components().any(|c| {
                    matches!(
                        c,
                        Component::ParentDir | Component::RootDir | Component::Prefix(_)
                    )
                }) {
                    return Err(XflError::MissingEntry(name.to_string()));
                }
                // Library-relative fallback (`Bitmaps/x.jpg` for
                // `LIBRARY/Bitmaps/x.jpg`), mirroring the zip side.
                for cand in [rel.to_path_buf(), Path::new("LIBRARY").join(rel)] {
                    if let Ok(bytes) = std::fs::read(root.join(&cand)) {
                        return Ok(bytes);
                    }
                    if let Some(bytes) = read_folder_folded(root, &cand) {
                        return Ok(bytes);
                    }
                }
                Err(XflError::MissingEntry(name.to_string()))
            }
        }
    }

    /// Read one entry as UTF-8 text.
    ///
    /// # Errors
    /// See [`Self::read`]; invalid UTF-8 surfaces as a parse error.
    pub fn read_text(&self, name: &str) -> Result<String, XflError> {
        let bytes = self.read(name)?;
        String::from_utf8(bytes).map_err(|e| XflError::Parse(format!("{name}: {e}")))
    }

    /// Parse the package `DOMDocument.xml`.
    ///
    /// # Errors
    /// Missing entry, XML syntax error, or unexpected root element.
    pub fn parse_document(&self) -> Result<DomDocument, XflError> {
        let text = self.read_text("DOMDocument.xml")?;
        crate::parse::parse_document(&text, "DOMDocument.xml")
    }

    /// Parse `PublishSettings.xml` beside `DOMDocument.xml`;
    /// `Ok(None)` when the entry is absent.
    ///
    /// # Errors
    /// XML syntax error or I/O failure other than a missing entry.
    pub fn parse_publish_settings(
        &self,
    ) -> Result<Option<crate::publish::PublishSettings>, XflError> {
        match self.read_text("PublishSettings.xml") {
            Ok(text) => {
                crate::publish::parse_publish_settings(&text, "PublishSettings.xml").map(Some)
            }
            Err(XflError::MissingEntry(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Parse one symbol entry (`LIBRARY/<path>.xml`).
    ///
    /// # Errors
    /// Missing entry, XML syntax error, or unexpected root element.
    pub fn parse_symbol(&self, href: &str) -> Result<crate::model::SymbolItem, XflError> {
        let text = self.read_text(href)?;
        crate::parse::parse_symbol(&text, href)
    }

    /// Parse every symbol the document's `<symbols>` includes.
    /// Include hrefs resolve as authored first, then under
    /// `LIBRARY/` (exports write bare library-relative paths such as
    /// `Arm/hand.xml` for `LIBRARY/Arm/hand.xml`), then with an
    /// `.xml` suffix appended (bare extensionless library names
    /// such as `Arm/hand` for `LIBRARY/Arm/hand.xml`).
    ///
    /// # Errors
    /// The first failing include (missing entry or parse error).
    pub fn resolve_symbols(
        &self,
        document: &DomDocument,
    ) -> Result<Vec<crate::model::SymbolItem>, XflError> {
        document
            .symbol_includes
            .iter()
            .map(|href| match self.parse_symbol(href) {
                // Only a missing entry retries under LIBRARY/;
                // a genuine XML/parse error at the authored path
                // surfaces as-is instead of being masked by a
                // synthetic double-prefixed miss.
                Ok(symbol) => Ok(symbol),
                Err(XflError::MissingEntry(_)) => {
                    match self.parse_symbol(&format!("LIBRARY/{href}")) {
                        Ok(symbol) => Ok(symbol),
                        Err(XflError::MissingEntry(_)) => {
                            self.parse_symbol(&format!("LIBRARY/{href}.xml"))
                        }
                        Err(e) => Err(e),
                    }
                }
                Err(e) => Err(e),
            })
            .collect()
    }
}

/// Case-insensitive fallback for folder packages: the same
/// shared rule as the zip backend — the lexicographically
/// smallest entry name (full relative path, `/`-joined) that is
/// ASCII-folded-equal to the requested name. Searching the full
/// inventory (rather than descending per component) is what
/// makes the two backends choose identical winners when entries
/// differ only by case at several components: a per-component
/// exact step can descend into a different tree than the
/// full-name smallest. `None` on any miss.
fn read_folder_folded(root: &Path, rel: &Path) -> Option<Vec<u8>> {
    let mut want = String::new();
    for component in rel.components() {
        match component {
            Component::Normal(part) => {
                if !want.is_empty() {
                    want.push('/');
                }
                want.push_str(&part.to_string_lossy());
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    let mut entries = Vec::new();
    walk_folder(root, root, &mut entries).ok()?;
    let candidate = entries
        .iter()
        .map(|e| e.name.as_str())
        .filter(|name| name.eq_ignore_ascii_case(&want))
        .min()?;
    std::fs::read(root.join(candidate)).ok()
}

fn walk_folder(root: &Path, dir: &Path, out: &mut Vec<PackageEntry>) -> Result<(), XflError> {
    // Iterative (explicit stack): directory depth is bounded by
    // PATH_MAX in practice, but the recursive form had no cap.
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        // Canonical order (FLEX-8): `readdir` sequence is
        // filesystem dependent.
        let mut entries: Vec<_> = std::fs::read_dir(&dir)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let name = match path.strip_prefix(root) {
                    Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
                    Err(_) => path.to_string_lossy().into_owned(),
                };
                out.push(PackageEntry {
                    name,
                    size: entry.metadata()?.len(),
                });
            }
        }
    }
    Ok(())
}
