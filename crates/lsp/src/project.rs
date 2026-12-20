//! On-disk project context: sibling `.as` files under the
//! configured source paths, loaded into the document store so
//! resolution (definition, hover, references, diagnostics,
//! workspace symbols) sees files the client never opened.
//!
//! Configuration is `initializationOptions.sourcePaths` at
//! `initialize` (relative entries resolve against
//! `rootUri`/`rootPath`, like `swcPaths`); when the key is
//! absent the root itself is the single source path, and an
//! explicit empty array disables loading entirely.
//!
//! Loading is import/package driven, never a blind tree walk:
//! for every ActionScript document in the store, the files its
//! imports name (`a.b.C` → `<source>/a/b/C.as`, `a.b.*` → that
//! directory's `.as` files) and its own package directory's
//! `.as` files are candidates; missing candidates that exist
//! on disk load as ordinary documents (open documents always
//! win for the same URI), transitively, until a fixpoint.
//! Unreadable/missing files are silently absent — the open-set
//! behavior stands. Loading runs lazily when the store changed
//! (`dirty`), before diagnostics publish and before requests,
//! and reads each file once per session: a file edited outside
//! the editor keeps its loaded text until the client opens it
//! (the open copy then wins), saves it (`didSave`), or reports
//! it via `didChangeWatchedFiles` — those invalidate the
//! loader-owned copy and the next ensure re-reads the file.
//! Client-opened documents are never invalidated that way.
//! `didClose` of a loaded file unloads it; the next ensure may
//! reload it.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::documents::{Document, DocumentKind, DocumentStore};

/// Source-path configuration plus the lazy-load dirty flag.
#[derive(Debug, Default)]
pub struct Project {
    source_paths: Vec<PathBuf>,
    dirty: bool,
    /// URIs this loader inserted (vs client-opened): watched-file
    /// and save invalidation applies only to these — a
    /// client-opened document's text is authoritative and is
    /// never discarded for an on-disk change.
    loaded: HashSet<String>,
}

impl Project {
    /// Configure from `initialize` params (see module docs).
    #[must_use]
    pub fn load(params: &Value) -> Self {
        let base = crate::swc::root_base(params);
        let configured = params
            .get("initializationOptions")
            .and_then(|opts| opts.get("sourcePaths"));
        let source_paths = match configured {
            Some(Value::Array(entries)) => entries
                .iter()
                .filter_map(Value::as_str)
                .map(|raw| crate::swc::resolve_path(raw, base.as_deref()))
                .collect(),
            // Absent (or malformed): the root is the source path.
            _ => base.into_iter().collect(),
        };
        Self {
            source_paths,
            dirty: true,
            loaded: HashSet::new(),
        }
    }

    /// The client opened `uri`: its text is authoritative now,
    /// no longer a loader-owned copy.
    pub fn mark_opened(&mut self, uri: &str) {
        self.loaded.remove(uri);
    }

    /// `uri` left the store (`didClose`): forget any loader
    /// ownership so a later invalidation does not act on it.
    pub fn forget_loaded(&mut self, uri: &str) {
        self.loaded.remove(uri);
    }

    /// Drop the loader-owned copy of `uri` from `docs` (it was
    /// edited, saved, or deleted on disk), returning whether
    /// one was dropped. Client-opened documents are untouched.
    pub fn invalidate_loaded(&mut self, docs: &mut DocumentStore, uri: &str) -> bool {
        if self.loaded.remove(uri) {
            docs.remove(uri);
            true
        } else {
            false
        }
    }

    /// Mark the store changed (open/change/close): the next
    /// ensure re-derives candidates from current texts.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Load missing candidate files into `docs` (see module
    /// docs). No-op when nothing changed or no paths configured.
    pub fn ensure(&mut self, docs: &mut DocumentStore) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        if self.source_paths.is_empty() {
            return;
        }
        loop {
            let candidates = candidate_files(docs, &self.source_paths);
            let mut loaded_any = false;
            for path in candidates {
                let uri = path_to_uri(&path);
                if docs.contains_key(&uri) {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    let document = Document::new(uri, "actionscript3".to_string(), None, text);
                    self.loaded.insert(document.uri.clone());
                    docs.insert(document.uri.clone(), document);
                    loaded_any = true;
                }
            }
            if !loaded_any {
                return;
            }
        }
    }
}

/// Files the store's documents reference: import targets and
/// same-package directory members under every source path.
fn candidate_files(docs: &DocumentStore, source_paths: &[PathBuf]) -> BTreeSet<PathBuf> {
    let mut out = BTreeSet::new();
    for doc in docs.values() {
        if doc.kind() != DocumentKind::ActionScript {
            continue;
        }
        let Ok(program) = ash_asc_parser::parser::parse_all(&doc.text) else {
            continue;
        };
        for package in &program.packages {
            let pkg = package.name.as_deref().unwrap_or_default();
            for sp in source_paths {
                add_dir_files(&pkg.replace('.', "/"), sp, &mut out);
            }
            for item in &package.items {
                let ash_asc_parser::ast::PackageItem::Import(import) = item else {
                    continue;
                };
                add_import(import.path, source_paths, &mut out);
            }
        }
        for stmt in &program.statements {
            if let ash_asc_parser::ast::StmtKind::Import(import) = &stmt.kind {
                add_import(import.path, source_paths, &mut out);
            }
        }
        if program.packages.is_empty() {
            for sp in source_paths {
                add_dir_files("", sp, &mut out);
            }
        }
    }
    out
}

/// The import target(s) of one written import path.
fn add_import(
    path: ash_asc_parser::ast::ImportPath,
    source_paths: &[PathBuf],
    out: &mut BTreeSet<PathBuf>,
) {
    if let Some(pkg) = path.wildcard_package() {
        for sp in source_paths {
            add_dir_files(&pkg.as_str().replace('.', "/"), sp, out);
        }
    } else {
        let rel = format!("{}.as", path.to_string().replace('.', "/"));
        for sp in source_paths {
            out.insert(sp.join(&rel));
        }
    }
}

/// Every `.as` file directly in `<sp>/<rel_dir>`.
fn add_dir_files(rel_dir: &str, sp: &Path, out: &mut BTreeSet<PathBuf>) {
    let dir = if rel_dir.is_empty() {
        sp.to_path_buf()
    } else {
        sp.join(rel_dir)
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "as") {
            out.insert(path);
        }
    }
}

/// `file://` URI for a filesystem path (percent-encoding bytes
/// outside the unreserved set, so `uri_to_path` round-trips).
fn path_to_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'.' | b'_' | b'-' | b'~' => {
                uri.push(char::from(byte));
            }
            _ => {
                uri.push('%');
                let _ = write!(uri, "{byte:02X}");
            }
        }
    }
    uri
}
