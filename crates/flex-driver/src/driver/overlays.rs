//! Unsaved-buffer source overlays (FLEX-316 slice 3): applying
//! `CompileConfig::source_overlays` texts to file-backed sources
//! before any adapter reads them.

use super::{Driver, Source};

impl Driver<'_> {
    /// Apply unsaved-buffer overlays (FLEX-316 slice 3) to every
    /// file-backed source whose path matches an overlay key.
    /// Runs at `compile` entry (roots, before extensions read
    /// them) and at every `batch` (PreLink-injected deps):
    /// idempotent because applied sources carry inline text.
    pub(super) fn apply_source_overlays(&self, sources: &mut [Source]) {
        if self.config.source_overlays.is_empty() {
            return;
        }
        for source in sources.iter_mut() {
            if source.inline_text.is_some() {
                continue;
            }
            if let Some(text) = overlay_text_for(&self.config.source_overlays, source) {
                source.apply_overlay_text(text);
            }
        }
    }
}

/// Overlay text for one file-backed source: exact
/// `file_path`/name-path match first, then canonicalized
/// equality (source-path joins spell the same file differently
/// than an editor URI does). Missing files simply never match
/// canonically — unsaved new files still hit the exact path.
fn overlay_text_for<'a>(
    overlays: &'a std::collections::BTreeMap<std::path::PathBuf, String>,
    source: &Source,
) -> Option<&'a str> {
    let mut candidates: Vec<&std::path::Path> = Vec::new();
    if let Some(path) = source.file_path.as_deref() {
        candidates.push(path);
    }
    candidates.push(std::path::Path::new(&source.name));
    for candidate in &candidates {
        if let Some(text) = overlays.get(*candidate) {
            return Some(text);
        }
    }
    for candidate in &candidates {
        let Ok(want) = candidate.canonicalize() else {
            continue;
        };
        for (key, text) in overlays {
            if key.canonicalize().is_ok_and(|have| have == want) {
                return Some(text);
            }
        }
    }
    None
}
