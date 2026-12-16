//! DigestTool re-export: `Swc.setDigest` + `Swc.save`
//! (`CatalogWriter` render) + `SwcDynamicArchive.save` (Ant-style
//! ZIP) / `SwcDirectoryArchive.putFile`, the write tail of
//! `flex2.tools.DigestTool` (`DigestTool.java:123-142`).
//!
//! Byte fidelity notes: the catalog replicates
//! `CatalogWriter` structure and Java hash-collection
//! iteration orders (see [`super::javahash`]), respelled
//! through genco-xml (FLEX-32): intra-tag spellings are
//! normalized and attribute values XML-escaped, the parsed
//! catalog identical (the golden-harness `canon_catalog`
//! tag-spacing mask equates the spellings). ZIP containers
//! replicate the flex
//! `ZipOutputStream` framing (version 20, data descriptors,
//! DEFLATED level-default zlib streams — verified byte-equal
//! against the reference). The reference's two nondeterminisms
//! (`<file mod>` millisecond digits from the `Calendar` field quirk
//! in `fromDosTime`, and the catalog entry's DOS time from
//! `Swc.save`'s `new Date()`) are NOT mirrored: both derive from
//! the reproducible epoch / UTC conversion instead, so re-export
//! is byte-identical across runs and zones (FLEX-8; the comparator
//! masks both fields against the reference).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::dostime::dos_to_epoch_millis;
use super::javahash::{hashmap_order, hashset_order};
use super::ordered_catalog::OrderedCatalog;
use crate::archive::SwcArchive;
use crate::types::Digest;

/// Save-stage failure kinds, keyed to the DigestTool catch sites:
/// script-name duplication and exploded-write failures are
/// `SwcException`s the tool swallows silently (exit 0, no
/// message); ZIP save failures print a one-line IO diagnostic
/// and then continue as success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// `SwcException.ScriptUsedMultipleTimes` from the writer.
    ScriptUsedMultipleTimes(String),
    /// `SwcException.FileNotWritten` from the directory archive.
    FileNotWritten { file: String, message: String },
    /// One-line IO diagnostic the save prints to stderr before the
    /// tool continues to its success path.
    ZipSaveFailed(String),
}

/// The archive half of an export: entry insertion sequences and
/// per-entry modification stamps, in load order.
#[derive(Debug, Clone)]
pub enum ExportArchive {
    /// Zipped SWC. `order` is central-directory order;
    /// `dos_times` the raw packed DOS stamps.
    Zip {
        order: Vec<String>,
        dos_times: HashMap<String, u32>,
        entries: HashMap<String, Vec<u8>>,
    },
    /// Exploded SWC directory: recursive `SwcDirectoryArchive`
    /// walk order (`readFiles`, `SwcDirectoryArchive.java:62-79`)
    /// with each file's `lastModified` millis.
    Exploded {
        root: PathBuf,
        files: Vec<(String, i64)>,
    },
}

impl ExportArchive {
    #[must_use]
    pub fn from_archive(archive: &SwcArchive) -> Self {
        ExportArchive::Zip {
            order: archive.entry_order.clone(),
            dos_times: archive.dos_times.clone(),
            entries: archive.entries.clone(),
        }
    }

    /// Walk an exploded SWC directory (`SwcDirectoryArchive.load`):
    /// depth-first in `readdir` order, relative paths with `/`.
    #[must_use]
    pub fn from_exploded(root: &Path) -> Self {
        let mut files = Vec::new();
        walk_exploded(root, "", &mut files);
        ExportArchive::Exploded {
            root: root.to_path_buf(),
            files,
        }
    }

    /// `(name, mod-millis)` pairs in the order `CatalogWriter`
    /// iterates the archive files map, plus the map size the
    /// `feature-files` adjustment reads (`Swc.save:404-405`).
    #[must_use]
    pub fn writer_files(&self) -> (Vec<(String, i64)>, usize) {
        match self {
            ExportArchive::Zip {
                order, dos_times, ..
            } => {
                // Two hash stages: the flex ZipFile enumerates
                // CEN entries from its Hashtable, and the archive
                // loader feeds that sequence into its files
                // HashMap (SwcLazyReadArchive.load).
                let refs: Vec<&str> = order.iter().map(String::as_str).collect();
                let stage_a: Vec<usize> = super::javahash::hashtable_enumeration(&refs);
                let stage_a_names: Vec<&str> = stage_a.iter().map(|pos| refs[*pos]).collect();
                let files =
                    hashmap_order(&stage_a_names.iter().map(|n| Some(*n)).collect::<Vec<_>>())
                        .into_iter()
                        .map(|pos| {
                            let name = order[stage_a[pos]].clone();
                            let dos = dos_times.get(&name).copied().unwrap_or(0);
                            // No wall-clock millisecond field and no
                            // local-zone conversion (FLEX-8): the
                            // reference's `Calendar` jitter made
                            // re-export bytes run- and zone-dependent.
                            (name, dos_to_epoch_millis(dos))
                        })
                        .collect();
                (files, order.len())
            }
            ExportArchive::Exploded { files, .. } => {
                // getFiles() rebuilds a HashMap by iterating the
                // fileList HashSet: two hash-order stages.
                let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
                let stage1: Vec<&str> = hashset_order(&names)
                    .into_iter()
                    .map(|pos| names[pos])
                    .collect();
                let mods: HashMap<&str, i64> =
                    files.iter().map(|(n, m)| (n.as_str(), *m)).collect();
                let ordered = hashset_order(&stage1)
                    .into_iter()
                    .map(|pos| stage1[pos])
                    .collect::<Vec<_>>();
                (
                    ordered
                        .into_iter()
                        .map(|n| (n.to_string(), mods.get(n).copied().unwrap_or(0)))
                        .collect(),
                    files.len(),
                )
            }
        }
    }
}

fn walk_exploded(dir: &Path, prefix: &str, out: &mut Vec<(String, i64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    // Canonical directory order: `readdir` sequence is filesystem
    // dependent and feeds the hash-order stages below (FLEX-8).
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let path = entry.path();
        if path.is_dir() {
            walk_exploded(&path, &rel, out);
        } else {
            out.push((rel, file_mtime_millis(&path)));
        }
    }
}

fn file_mtime_millis(path: &Path) -> i64 {
    let Ok(modified) = std::fs::metadata(path).and_then(|m| m.modified()) else {
        return 0;
    };
    match modified.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_millis()).unwrap_or(i64::MAX),
        Err(e) => -i64::try_from(e.duration().as_millis()).unwrap_or(i64::MAX),
    }
}

/// `Swc.setDigest(Swc.LIBRARY_SWF, digest)`: publishes into the
/// `library.swf` library's digest map when such a library exists,
/// silently does nothing otherwise (`Swc.java:624-641`).
pub fn set_library_digest(catalog: &mut OrderedCatalog, digest: &Digest) {
    if let Some(lib) = catalog
        .libraries
        .iter_mut()
        .find(|l| l.path == crate::archive::LIBRARY_SWF)
    {
        lib.digests.push(digest.clone());
    }
}
