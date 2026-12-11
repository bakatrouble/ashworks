//! Incremental-cache verdicts (`PersistenceStore` spike).

use std::collections::HashMap;

use super::source::Source;

/// Incremental cache verdict per source, mirroring the
/// `validateCompilationUnits` classification (`updated`,
/// `updatedWithStableSignature`, `affected`, `deleted`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    /// Fingerprint unchanged — reuse cached unit.
    Fresh,
    /// Content changed but public signature identical — dependents unaffected.
    UpdatedStableSignature,
    /// Content/signature changed — recompile plus dependents.
    Updated,
}

/// Minimal fingerprint cache standing in for `PersistenceStore`
/// (monolithic file, `major_version`/`minor_version`, SWF-encoded assets).
/// Real strategy (see spike doc): checksum-gated load, dependency-graph
/// propagation of `affected`, atomic rewrite on persist.
#[derive(Debug, Default)]
pub struct IncrementalCache {
    fingerprints: HashMap<String, u64>,
    signatures: HashMap<String, u64>,
}

impl IncrementalCache {
    #[must_use]
    pub fn new() -> Self {
        IncrementalCache::default()
    }

    pub fn remember(&mut self, source: &Source, signature: u64) {
        self.fingerprints
            .insert(source.name.clone(), source.fingerprint);
        self.signatures.insert(source.name.clone(), signature);
    }

    #[must_use]
    pub fn check(&self, source: &Source, signature: u64) -> Freshness {
        match self.fingerprints.get(&source.name) {
            None => Freshness::Updated,
            Some(prev) if *prev != source.fingerprint => match self.signatures.get(&source.name) {
                Some(sig) if *sig == signature => Freshness::UpdatedStableSignature,
                _ => Freshness::Updated,
            },
            Some(_) => Freshness::Fresh,
        }
    }
}
