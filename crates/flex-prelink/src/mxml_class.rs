//! `(package, ClassName)` derivation from MXML source paths
//! (`DocumentInfo` semantics, split from `mxml_model` for the layout
//! cap).

use flex_resolve::sanitize_ident;

/// Derive `(package, ClassName)` from a source path, mirroring `DocumentInfo`
/// (package from relative path, class from short name).
#[must_use]
pub fn derive_mxml_class(source_name: &str) -> (String, String) {
    derive_mxml_class_in(source_name, &[])
}

/// Lexically normalized path segments: empty and `.` segments drop,
/// `..` pops the previous segment (never below the root of an
/// absolute path; leading `..` of a relative path is kept). Returns
/// `(is_absolute, segments)`; an absolute path with no segments is
/// the filesystem root.
fn normalized_segments(path: &str) -> (bool, Vec<String>) {
    let absolute = path.starts_with('/');
    let mut segments: Vec<String> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if matches!(segments.last().map(String::as_str), Some(prev) if prev != "..") {
                    segments.pop();
                } else if !absolute {
                    segments.push("..".to_string());
                }
            }
            part => segments.push(part.to_string()),
        }
    }
    (absolute, segments)
}

/// Join normalized segments back to slash form.
fn join_segments(absolute: bool, segments: &[String]) -> String {
    if absolute {
        if segments.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", segments.join("/"))
        }
    } else {
        segments.join("/")
    }
}

/// Segment list of `segments` made absolute the way Java's canonical
/// paths are (`LocalFile.getName` → `FileUtil.getCanonicalPath`,
/// `LocalFile.java:54-63`, `FileUtil.java:334-344`): a relative path
/// resolves against the working directory. Lexical only — no
/// filesystem access, so synthesized names and nonexistent roots
/// behave the same as real ones; already-absolute segments and the
/// cwd-failure fallback pass through unchanged.
fn absolutized_segments(absolute: bool, segments: &[String]) -> Vec<String> {
    if absolute {
        return segments.to_vec();
    }
    let Ok(cwd) = std::env::current_dir() else {
        return segments.to_vec();
    };
    let (_, mut out) = normalized_segments(&cwd.to_string_lossy().replace('\\', "/"));
    for segment in segments {
        if segment == ".." {
            if matches!(out.last().map(String::as_str), Some(prev) if prev != "..") {
                out.pop();
            }
        } else {
            out.push(segment.clone());
        }
    }
    out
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
///
/// Both sides are compared segment-wise after lexical dot-segment
/// normalization, mirroring Java's canonical-path comparison:
/// directories enter `addPathElements` under their canonical
/// `VirtualFile.getName()` (`SourcePath.java:290-323`,
/// `LocalFile.java:54-63`) and source names are canonical too, so a
/// root spelled `/tmp/x/.` (the absolutized form of
/// `sourcepath:.`) prefix-matches an absolute source under
/// `/tmp/x`, and a verbatim `.` root relativizes absolute sources
/// under the working directory exactly like relative ones
/// (FLEX-313). Segment-wise matching also keeps `/sdk/src` from
/// matching `/sdk/src-other` (cf. the separator tacked on in
/// `calculateRelativePath`, `SourceList.java:122-144`).
#[must_use]
pub fn derive_mxml_class_in(source_name: &str, roots: &[String]) -> (String, String) {
    let normalized = source_name.replace('\\', "/");
    let (source_absolute, source_segments) = normalized_segments(&normalized);
    let mut rest = join_segments(source_absolute, &source_segments);
    if !roots.is_empty() {
        let source_abs = absolutized_segments(source_absolute, &source_segments);
        for root in roots {
            let (root_absolute, root_segments) = normalized_segments(&root.replace('\\', "/"));
            // Same-form paths relativize lexically first (preserves
            // relative-source tails verbatim); only cross-form pairs
            // (absolute source vs relative root and back) need the
            // cwd-absolutized comparison.
            let candidate: Option<Vec<String>> = if source_absolute == root_absolute
                && source_segments.len() > root_segments.len()
                && source_segments[..root_segments.len()] == root_segments[..]
            {
                Some(source_segments[root_segments.len()..].to_vec())
            } else {
                let root_abs = absolutized_segments(root_absolute, &root_segments);
                (source_abs.len() > root_abs.len() && source_abs[..root_abs.len()] == root_abs[..])
                    .then(|| source_abs[root_abs.len()..].to_vec())
            };
            if let Some(candidate) = candidate
                && !candidate.is_empty()
            {
                rest = candidate.join("/");
                break;
            }
        }
    }
    let mut parts: Vec<&str> = rest.split('/').collect();
    let file = parts.pop().unwrap_or(rest.as_str());
    let stem = file.split('.').next().unwrap_or(file);
    let package = parts
        .into_iter()
        .map(sanitize_ident)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(".");
    (package, sanitize_ident(stem))
}
