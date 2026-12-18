//! `(package, ClassName)` derivation from MXML source paths
//! (`DocumentInfo` semantics, split from `mxml_model` for the layout
//! cap).

use super::sanitize_ident;

/// Derive `(package, ClassName)` from a source path, mirroring `DocumentInfo`
/// (package from relative path, class from short name).
#[must_use]
pub fn derive_mxml_class(source_name: &str) -> (String, String) {
    derive_mxml_class_in(source_name, &[])
}

/// [`derive_mxml_class`] relativized to the source-path roots: the
/// package comes from the path relative to the FIRST root containing
/// the file, in list order — Java `SourceList.calculatePathRoot`
/// (`SourceList.java:107-118`) scans `directories` in order and
/// returns the first prefix match (the list heads the application
/// parent only when uncovered, `SourcePath.java:277-288`, then the
/// declared entries in order, `:290-323`). The longest match would
/// name the file's own directory whenever the (covered) parent is
/// listed, losing the package. No matching root falls back to the
/// full-path derivation.
#[must_use]
pub fn derive_mxml_class_in(source_name: &str, roots: &[String]) -> (String, String) {
    let normalized = source_name.replace('\\', "/");
    let mut rest = normalized.as_str();
    for root in roots {
        let root = root.replace('\\', "/");
        let root = root.trim_end_matches('/');
        let candidate = if root.is_empty() || root == "." {
            // A verbatim `.` root only relativizes relative source
            // names; an absolute source falls through to later
            // roots (Java compares absolute directory paths here).
            if normalized.starts_with('/') {
                ""
            } else {
                normalized.strip_prefix("./").unwrap_or(&normalized)
            }
        } else {
            normalized
                .strip_prefix(root)
                .and_then(|tail| tail.strip_prefix('/'))
                .unwrap_or("")
        };
        if !candidate.is_empty() {
            rest = candidate;
            break;
        }
    }
    let mut parts: Vec<&str> = rest.split('/').collect();
    let file = parts.pop().unwrap_or(rest);
    let stem = file.split('.').next().unwrap_or(file);
    let package = parts
        .into_iter()
        .map(sanitize_ident)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(".");
    (package, sanitize_ident(stem))
}
