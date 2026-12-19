//! `flex-source`: the two-method source-provider seam shared by
//! the AS3 compile path (`asc-semantics` embedders/tests,
//! `flex-lsp`) and the AS2 frontend (`flex-as2`) — FLEX-332
//! (item R7 of `docs/workflow/rascal-vs-flex-architecture.md`).
//!
//! The trait and the filesystem implementation are derived from
//! Rascal 0.3.6 (`crates/rascal/src/provider.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`), moved verbatim
//! from `flex-as2`'s port (`provider.rs`, FLEX-324) so both
//! frontends implement and consume one definition instead of a
//! second, look-alike design. Copyright (c) 2025 Nathan Adams,
//! licensed under the Apache License, Version 2.0; see the
//! repository root `LICENSE` and `NOTICE` ("Rascal" entry).
//!
//! Signature note: `load` returns the Rascal trait's
//! `Result<String, io::Error>` rather than the `Option<Arc<str>>`
//! sketched in the R7 item. Propagating the `io::Error` keeps
//! "missing" distinguishable from "unreadable / invalid UTF-8"
//! for callers that surface load failures (`flex-as2`'s
//! `ProgramBuilder`), while `asc-semantics`'
//! `Resolver::add_source_from_provider` reserves its `None`
//! outcome for parse failure only. The filesystem implementation
//! lives here, not in a driver crate, because `flex-as2` is the
//! second consumer and neither frontend may depend on the other.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// A source provider: the whole seam is `load` plus `is_file`.
///
/// Implementations return owned values (no borrows of caller or
/// provider storage), so embedders can stage sources anywhere —
/// a filesystem tree, an editor's open-document store, or a
/// plain in-memory map in tests.
// Deriving from Rascal 0.3.6 `crates/rascal/src/provider.rs`
// (see the crate-level attribution note).
pub trait SourceProvider {
    /// Load the source text at `path`.
    ///
    /// # Errors
    /// Returns an [`std::io::Error`] when the source is missing
    /// or cannot be read as UTF-8 text.
    fn load(&self, path: &str) -> Result<String, std::io::Error>;

    /// Whether `path` names a source this provider can load.
    fn is_file(&self, path: &str) -> bool;
}

impl<P: SourceProvider + ?Sized> SourceProvider for &P {
    fn load(&self, path: &str) -> Result<String, std::io::Error> {
        (**self).load(path)
    }

    fn is_file(&self, path: &str) -> bool {
        (**self).is_file(path)
    }
}

impl<P: SourceProvider + ?Sized> SourceProvider for Box<P> {
    fn load(&self, path: &str) -> Result<String, std::io::Error> {
        (**self).load(path)
    }

    fn is_file(&self, path: &str) -> bool {
        (**self).is_file(path)
    }
}

/// Filesystem provider rooted at one or more directories.
///
/// `load`/`is_file` try each root in order (`root.join(path)`);
/// the first file found wins. Derived from Rascal 0.3.6
/// `crates/rascal/src/provider.rs` via `flex-as2` (see the
/// crate-level attribution note).
#[derive(Debug, Clone)]
pub struct FileSystemSourceProvider {
    roots: Vec<PathBuf>,
}

impl FileSystemSourceProvider {
    /// Provider rooted at a single directory.
    #[must_use]
    pub fn with_root(root: PathBuf) -> Self {
        Self::with_roots(vec![root])
    }

    /// Provider rooted at several directories, tried in order.
    #[must_use]
    pub fn with_roots(roots: Vec<PathBuf>) -> Self {
        Self { roots }
    }
}

impl SourceProvider for FileSystemSourceProvider {
    fn load(&self, path: &str) -> Result<String, std::io::Error> {
        for root in &self.roots {
            let actual_path = root.join(path);
            if actual_path.is_file() {
                return std::fs::read_to_string(actual_path);
            }
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "File not found",
        ))
    }

    fn is_file(&self, path: &str) -> bool {
        for root in &self.roots {
            let actual_path = root.join(path);
            if actual_path.is_file() {
                return true;
            }
        }
        false
    }
}

/// In-memory provider over a `path -> text` map: the
/// tempdir-free test/embedding impl (FLEX-332). Paths are exact
/// string keys — no normalization, matching how the drivers
/// label compilation units.
#[derive(Debug, Clone, Default)]
pub struct InMemorySourceProvider {
    sources: BTreeMap<String, String>,
}

impl InMemorySourceProvider {
    /// Empty provider; add sources with [`Self::insert`] or
    /// [`Self::with_source`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert (or replace) one source, returning the previous
    /// text at `path` when there was one.
    pub fn insert(&mut self, path: impl Into<String>, source: impl Into<String>) -> Option<String> {
        self.sources.insert(path.into(), source.into())
    }

    /// Builder-style [`Self::insert`]: `provider.with_source(p, t)`.
    #[must_use]
    pub fn with_source(mut self, path: impl Into<String>, source: impl Into<String>) -> Self {
        self.insert(path, source);
        self
    }
}

impl FromIterator<(String, String)> for InMemorySourceProvider {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(iter: I) -> Self {
        Self {
            sources: iter.into_iter().collect(),
        }
    }
}

impl SourceProvider for InMemorySourceProvider {
    fn load(&self, path: &str) -> Result<String, std::io::Error> {
        self.sources
            .get(path)
            .cloned()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "File not found"))
    }

    fn is_file(&self, path: &str) -> bool {
        self.sources.contains_key(path)
    }
}
