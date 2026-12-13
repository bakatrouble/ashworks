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

/// Derive the document package name from a package path: file
/// basename minus a trailing `.xfl`/`.fla` suffix (case verbatim),
/// plus `_fla` — Animate's `<stem>_fla.MainTimeline` package shape.
fn document_package_from_path(path: &Path) -> String {
    let base = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let stem = base
        .strip_suffix(".xfl")
        .or_else(|| base.strip_suffix(".fla"))
        .unwrap_or(&base);
    format!("{stem}_fla")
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
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            if entry.is_dir() {
                continue;
            }
            // Windows-created zips may use `\` separators; normalize
            // to `/` so forward-slash reads (parse paths, hrefs)
            // resolve identically to folder packages. On a name
            // collision after normalization the later entry wins.
            let name = entry.name()?.replace('\\', "/");
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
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
    /// `.xfl`/`.fla` suffix, case verbatim, plus `_fla`.
    ///
    /// Derivation is a fallback: it matches paired dumps when the
    /// path preserves the authored `.fla` stem case (e.g.
    /// `BreathCounter.xfl` → `BreathCounter_fla`), but an extracted
    /// folder's case may differ from the authored stem (corpus:
    /// `EyeMakeupV1.xfl` → rule output `EyeMakeupV1_fla`, paired
    /// package is `eyeMakeupV1_fla`) — drivers that hold the
    /// authored source name should prefer it as an explicit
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
    /// present, always wins by the first lookup). The 53-package
    /// corpus contains no case-fold collisions, so valid-input
    /// behavior is unchanged.
    ///
    /// # Errors
    /// [`XflError::MissingEntry`] when absent, I/O error otherwise.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, XflError> {
        match &self.backend {
            Backend::Zip(files) => files
                .get(name)
                .or_else(|| {
                    files
                        .keys()
                        .find(|k| k.eq_ignore_ascii_case(name))
                        .and_then(|k| files.get(k))
                })
                .cloned()
                .ok_or_else(|| XflError::MissingEntry(name.to_string())),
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
                match std::fs::read(root.join(rel)) {
                    Ok(bytes) => Ok(bytes),
                    Err(_) => read_folder_folded(root, rel)
                        .ok_or_else(|| XflError::MissingEntry(name.to_string())),
                }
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
    /// `Arm/hand.xml` for `LIBRARY/Arm/hand.xml`).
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
            .map(|href| {
                self.parse_symbol(href)
                    .or_else(|_| self.parse_symbol(&format!("LIBRARY/{href}")))
            })
            .collect()
    }
}

/// Case-insensitive fallback descent for folder packages: per
/// path component, exact entry wins, else the lexicographically
/// smallest ASCII-folded-equal entry name at that level (equal
/// to the smallest folded-equal full entry name — folded-equal
/// paths share component boundaries). `None` on any miss.
fn read_folder_folded(root: &Path, rel: &Path) -> Option<Vec<u8>> {
    let mut cur = root.to_path_buf();
    for component in rel.components() {
        match component {
            Component::Normal(part) => {
                let exact = cur.join(part);
                if exact.exists() {
                    cur = exact;
                    continue;
                }
                let want = part.to_string_lossy();
                let mut best: Option<(String, PathBuf)> = None;
                for entry in std::fs::read_dir(&cur).ok()? {
                    let Ok(entry) = entry else { continue };
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.eq_ignore_ascii_case(&want)
                        && best.as_ref().is_none_or(|(seen, _)| name < *seen)
                    {
                        best = Some((name, entry.path()));
                    }
                }
                cur = best?.1;
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    std::fs::read(cur).ok()
}

fn walk_folder(root: &Path, dir: &Path, out: &mut Vec<PackageEntry>) -> Result<(), XflError> {
    // Iterative (explicit stack): directory depth is bounded by
    // PATH_MAX in practice, but the recursive form had no cap.
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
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
