//! Root-class inference for movie assembly (split from `movie_emit`).

use std::path::Path;

/// Root class for bootstrap inference: the root unit's first definition,
/// else the target file stem.
pub(super) fn root_class_of(units: &[flex_linker::LinkUnit], target: &str) -> String {
    units
        .iter()
        .find(|unit| unit.is_root)
        .and_then(|unit| unit.definitions.first())
        .cloned()
        .unwrap_or_else(|| {
            Path::new(target)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("Main")
                .to_string()
        })
}
