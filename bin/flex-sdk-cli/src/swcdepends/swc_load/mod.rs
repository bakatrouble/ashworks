//! SWC group loading (`SwcCache.getSwcs`/`getSwc`): path
//! resolution into an insertion-ordered (`LinkedHashMap`)
//! location map, catalog parsing via `flex-swc`, and the
//! `SwcNotLoaded` log line. Library iteration order is the
//! Java `HashMap` order over catalog document order.

use std::path::{Path, PathBuf};

use flex_swc::{ArchiveError, SwcArchive, is_newer_lib_version, parse_catalog_xml_strict};

/// One script dependency in catalog order: `(type, id)`. The
/// type is `None` for a typeless `<dep>` (Java `null`).
pub type Dep = (Option<String>, String);

#[derive(Debug, Clone)]
pub struct LoadedScript {
    pub name: String,
    pub modtime: i64,
    pub defs: Vec<String>,
    pub deps: Vec<Dep>,
}

#[derive(Debug, Clone)]
pub struct LoadedLibrary {
    pub path: String,
    pub scripts: Vec<LoadedScript>,
    /// `library.getDigest(SHA_256, signed=true) != null`.
    pub has_signed_sha256: bool,
}

#[derive(Debug, Clone)]
pub struct LoadedSwc {
    /// Canonical location (`SwcArchive` location).
    pub location: String,
    /// `Swc.getLastModified()` (the SWC file's mtime, millis).
    pub last_modified: i64,
    /// Libraries in Java `HashMap` iteration order.
    pub libraries: Vec<LoadedLibrary>,
}

mod catalog;

pub enum LoadFailure {
    /// `SwcNotLoaded` already logged by the loader (exit 1).
    Logged,
    /// `SwcNotFound` swallowed by the tool (exit 0). Only
    /// reachable if a committed path vanishes before loading.
    Silent,
}

fn canonical(p: &Path) -> String {
    std::fs::canonicalize(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

fn mtime_millis(p: &Path) -> i64 {
    std::fs::metadata(p)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0))
}

/// `SwcCache.getSwcGroup(paths).getSwcs()` order: paths in
/// order, directory scans in OS listing order, first location
/// wins (`LinkedHashMap.putAll` keeps the original slot).
pub fn load_group(
    paths: &[String],
    warnings_enabled: bool,
    err: &mut dyn std::fmt::Write,
) -> Result<Vec<LoadedSwc>, LoadFailure> {
    let mut order: Vec<String> = Vec::new();
    let mut by_location: std::collections::HashMap<String, LoadedSwc> =
        std::collections::HashMap::new();
    for path in paths {
        let targets = resolve_targets(path)?;
        for target in targets {
            let swc = load_one(&target, warnings_enabled, err)?;
            if !by_location.contains_key(&swc.location) {
                order.push(swc.location.clone());
            }
            by_location.insert(swc.location.clone(), swc);
        }
    }
    Ok(order
        .into_iter()
        .filter_map(|loc| by_location.remove(&loc))
        .collect())
}

enum TargetKind {
    Zip(PathBuf),
    Exploded(PathBuf),
}

fn resolve_targets(path: &str) -> Result<Vec<TargetKind>, LoadFailure> {
    let p = Path::new(path);
    if !p.exists() {
        return Err(LoadFailure::Silent);
    }
    let catalog_inside = p.join(flex_swc::CATALOG_XML);
    if !p.is_dir() || catalog_inside.exists() {
        let kind = if p.is_dir() {
            TargetKind::Exploded(p.to_path_buf())
        } else {
            TargetKind::Zip(p.to_path_buf())
        };
        return Ok(vec![kind]);
    }
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(p) {
        for entry in entries.flatten() {
            let candidate = entry.path();
            if candidate.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            #[expect(
                clippy::case_sensitive_file_extension_comparisons,
                reason = "mirrors Java lowercase-name endsWith checks (SwcCache.java); name is already lowercased"
            )]
            if name.ends_with("-generated.swc") || !name.ends_with(".swc") {
                continue;
            }
            if std::fs::File::open(&candidate).is_err() {
                continue;
            }
            out.push(TargetKind::Zip(candidate));
        }
    }
    Ok(out)
}

fn not_loaded(target_name: &str, cause: &str, err: &mut dyn std::fmt::Write) -> LoadFailure {
    let _ = writeln!(err, "Error: unable to load SWC {target_name}: {cause}");
    let _ = writeln!(err);
    LoadFailure::Logged
}

fn load_one(
    target: &TargetKind,
    warnings_enabled: bool,
    err: &mut dyn std::fmt::Write,
) -> Result<LoadedSwc, LoadFailure> {
    let (path, is_dir) = match target {
        TargetKind::Zip(p) => (p.clone(), false),
        TargetKind::Exploded(p) => (p.clone(), true),
    };
    let base_name = path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let location = canonical(&path);
    let last_modified = mtime_millis(&path);

    let catalog_text: String = if is_dir {
        let catalog_path = path.join(flex_swc::CATALOG_XML);
        let bytes = std::fs::read(&catalog_path).map_err(|e| {
            not_loaded(
                &base_name,
                &format!("{} ({})", catalog_path.to_string_lossy(), io_strerror(&e)),
                err,
            )
        })?;
        String::from_utf8(bytes).map_err(|e| not_loaded(&base_name, &e.to_string(), err))?
    } else {
        let archive = SwcArchive::open(Path::new(&location))
            .map_err(|e| not_loaded(&base_name, &catalog::archive_cause(&e), err))?;
        let Some(bytes) = archive.catalog_bytes() else {
            return Err(not_loaded(
                &base_name,
                &ArchiveError::CatalogMissing.to_string(),
                err,
            ));
        };
        String::from_utf8(bytes.to_vec()).map_err(|e| {
            not_loaded(
                &base_name,
                &ArchiveError::CatalogNotUtf8(e).to_string(),
                err,
            )
        })?
    };

    if let Err(cause) = catalog::check_wellformed(&catalog_text) {
        return Err(not_loaded(&base_name, &cause, err));
    }
    let catalog = parse_catalog_xml_strict(&catalog_text)
        .map_err(|e| not_loaded(&base_name, &catalog::catalog_cause(&e), err))?;

    // Swc.read OldVersion warning (Swc.java:507-518), gated by
    // the post-configuration warnings switch.
    if warnings_enabled
        && let Some(lib) = &catalog.versions.lib_version
        && is_newer_lib_version(Some(lib))
    {
        let _ = writeln!(
            err,
            "Warning: {location} version {lib} is incompatible with compiler version 1.2."
        );
        let _ = writeln!(err);
    }

    Ok(LoadedSwc {
        location,
        last_modified,
        libraries: catalog::libraries_of(&catalog, &catalog_text),
    })
}

/// OS strerror text without Rust's ` (os error N)` suffix.
#[must_use]
pub fn io_strerror(err: &std::io::Error) -> String {
    let text = err.to_string();
    match text.rfind(" (os error ") {
        Some(idx) => text[..idx].to_string(),
        None => text,
    }
}
