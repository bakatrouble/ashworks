//! Source provider trait + filesystem implementation.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/provider.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): moved verbatim.

use std::path::PathBuf;

pub trait SourceProvider {
    fn load(&self, path: &str) -> Result<String, std::io::Error>;

    fn is_file(&self, path: &str) -> bool;
}

pub struct FileSystemSourceProvider {
    roots: Vec<PathBuf>,
}

impl FileSystemSourceProvider {
    #[must_use]
    pub fn with_root(root: PathBuf) -> Self {
        Self::with_roots(vec![root])
    }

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
