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
/// package comes from the path relative to the longest root containing
/// the file (the target's parent is always a root — Java
/// `addApplicationParentToSourcePath`), so an absolute target in its
/// own directory lands in the root package. No matching root falls
/// back to the full-path derivation.
#[must_use]
pub fn derive_mxml_class_in(source_name: &str, roots: &[String]) -> (String, String) {
    let normalized = source_name.replace('\\', "/");
    let mut rest = normalized.as_str();
    let mut best = 0usize;
    for root in roots {
        let root = root.replace('\\', "/");
        let root = root.trim_end_matches('/');
        let candidate = if root.is_empty() || root == "." {
            normalized.strip_prefix("./").unwrap_or(&normalized)
        } else {
            normalized
                .strip_prefix(root)
                .and_then(|tail| tail.strip_prefix('/'))
                .unwrap_or("")
        };
        if !candidate.is_empty() && root.len() > best {
            best = root.len();
            rest = candidate;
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
