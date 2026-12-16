//! `SourcePathBase`/`SourcePath` file search (`SourcePath.java`).
//!
//! Java map: `SourcePath.findFile(String,…)` `:146-163`,
//! `SourcePathBase.findFile(File,String,String[])` `:444-464`,
//! `findFile(File,String,String)` `:466-494`, `hasDefinition` `:179-214`,
//! `hasPackage`/`hasDirectory` `SourcePath.java:165-177,216-235`,
//! `SourcePath.resolve` `:246-264`, `FileUtil.isSubdirectoryOf`
//! (`FileUtil.java:521-558`), and `MimeMappings` extension lookup
//! (`MimeMappings.java:53-77,237-253`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::sources::{mime_for_path, qname_to_relpath};
use crate::{Source, SourcePath};

/// `SourcePathBase.MoreThanOneComponentOfTheSameName` (`:625-637`):
/// two mime-typed files for one class name in one directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoreThanOneComponent {
    pub file1: String,
    pub file2: String,
}

impl std::fmt::Display for MoreThanOneComponent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // `compiler.SourcePathBase.MoreThanOneComponentOfTheSameName` (en).
        write!(
            f,
            "{} and {} can't co-exist in the same directory.",
            self.file1, self.file2
        )
    }
}

impl std::error::Error for MoreThanOneComponent {}

/// First file extension registered for `mime_type`
/// (`MimeMappings.findExtension` `:237-253`: the `[0]` entry for
/// multi-extension types). `None` mirrors the Java `null` return,
/// which string concatenation renders as `"null"` at the call site
/// (`findFile` `:480`).
#[must_use]
pub fn mime_extension(mime_type: &str) -> Option<&'static str> {
    // Default table, `MimeMappings` ctor `:53-77`.
    Some(match mime_type {
        "text/mxml" => ".mxml",
        "text/as" => ".as",
        "text/fxg" => ".fxg",
        "application/x-actionscript-bytecode" => ".abc",
        "text/css" => ".css",
        "text/properties" => ".properties",
        "image/jpeg" | "image/jpg" => ".jpg",
        "image/png" => ".png",
        "image/gif" => ".gif",
        "image/svg" | "image/svg-xml" => ".svg",
        "audio/mpeg" => ".mp3",
        "application/x-shockwave-flash" => ".swf",
        "text/xml" => ".xml",
        "application/x-font-truetype" => ".ttf",
        "application/x-font-truetype-collection" => ".ttc",
        "application/x-font-opentype" => ".otf",
        "application/x-dfont" => ".dfont",
        "application/x-pbj" => ".pbj",
        "image/tiff" => ".tiff",
        _ => return None,
    })
}

/// `SourcePathBase.findFile(File dir, String relativePath, String mimeType)`
/// (`:466-494`): single-mime probe with the `dirs` NO_DIR cache.
pub(crate) fn find_file_single_mime(
    directory: &str,
    relative_path: &str,
    mime_type: &str,
    dirs: &Mutex<HashMap<String, String>>,
) -> Option<PathBuf> {
    // `fullPath = directory.getPath() + separator + relativePath` (`:468`);
    // `dir` is everything before the last separator (`:469-478`).
    let full_path = format!("{directory}/{relative_path}");
    let dir_key: Option<String> = full_path.rfind('/').map(|i| full_path[..i].to_string());
    if let Some(key) = &dir_key
        && dirs
            .lock()
            .ok()
            .and_then(|cache| cache.get(key).cloned())
            .is_some_and(|value| value == SourcePath::NO_DIR)
    {
        return None;
    }
    // `path = relativePath + MimeMappings.getExtension(mimeType)` (`:480`);
    // an unmapped mime concatenates Java's `null`.
    let extension = mime_extension(mime_type).unwrap_or("null");
    let rel_with_ext = format!("{relative_path}{extension}");
    let candidate = Path::new(directory).join(&rel_with_ext);
    // `f.isFile() && getCanonicalPath(f).endsWith(path)` (`:483`).
    let canonical_ok = std::fs::canonicalize(&candidate).is_ok_and(|canon| {
        canon
            .to_string_lossy()
            .ends_with(rel_with_ext.replace('\\', "/").as_str())
    });
    if candidate.is_file() && canonical_ok {
        return Some(candidate);
    }
    // Cache the parent's existence exactly once (`:487-491`): any miss
    // whose `openFile` succeeded records the parent dir or NO_DIR.
    if let Some(key) = &dir_key
        && let Ok(mut cache) = dirs.lock()
        && !cache.contains_key(key)
    {
        let parent_is_dir = candidate.parent().is_some_and(Path::is_dir);
        cache.insert(
            key.clone(),
            if parent_is_dir {
                key.clone()
            } else {
                SourcePath::NO_DIR.to_string()
            },
        );
    }
    None
}

/// `SourcePathBase.findFile(File, String, String[])` (`:444-464`):
/// first hit wins; a second hit in the same directory is
/// [`MoreThanOneComponent`] with absolute paths (`:459`).
pub(crate) fn find_file_in_directory(
    directory: &str,
    relative_path: &str,
    mime_types: &[String],
    dirs: &Mutex<HashMap<String, String>>,
) -> Result<Option<PathBuf>, MoreThanOneComponent> {
    let mut found: Option<PathBuf> = None;
    for mime_type in mime_types {
        if let Some(f) = find_file_single_mime(directory, relative_path, mime_type, dirs) {
            if let Some(first) = found {
                return Err(MoreThanOneComponent {
                    file1: absolutize(first.as_path()),
                    file2: absolutize(f.as_path()),
                });
            }
            found = Some(f);
        }
    }
    Ok(found)
}

/// `File.getAbsolutePath()` (`FileUtil.java:334-344` canonical fallback
/// aside): cwd-joined when relative, no symlink resolution.
fn absolutize(path: &Path) -> String {
    if path.is_absolute() {
        return path.to_string_lossy().into_owned();
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(path)
        .to_string_lossy()
        .into_owned()
}

/// Cache key in Java class-name form `a.b:C`
/// (`CompilerAPI.constructClassName`, used at `:181,368`).
fn class_name_key(qname: &str) -> String {
    if qname.contains(':') {
        return qname.to_string();
    }
    match qname.rfind('.') {
        Some(i) => format!("{}:{}", &qname[..i], &qname[i + 1..]),
        None => format!(":{qname}"),
    }
}

impl SourcePath {
    /// `SourcePathBase.findFile(File, String, String[])` over this
    /// path's mime types (`:444-464`), exposed for the bundle path and
    /// tests.
    pub fn find_file_in_directory(
        &self,
        directory: &str,
        relative_path: &str,
    ) -> Result<Option<PathBuf>, MoreThanOneComponent> {
        find_file_in_directory(directory, relative_path, &self.mime_types, &self.dirs)
    }

    /// `SourcePath.findFile(String className, …)` (`:146-163`): first
    /// source-path directory holding the class wins; the hit is stored
    /// in the `sources` cache (`:157`).
    pub fn find_file(&self, qname: &str) -> Result<Option<PathBuf>, MoreThanOneComponent> {
        let result = self.find_file_inner(qname);
        // Slice 9: record the outcome for the enclosing probe
        // session (MXML parse1), if any.
        super::probe::record_probe(qname, &result);
        result
    }

    fn find_file_inner(&self, qname: &str) -> Result<Option<PathBuf>, MoreThanOneComponent> {
        let rel = qname_to_relpath(qname);
        let rel_str = rel.to_string_lossy().into_owned();
        for dir in &self.directories {
            if let Some(f) = find_file_in_directory(dir, &rel_str, &self.mime_types, &self.dirs)? {
                let mime = mime_for_path(&f).unwrap_or_default().to_string();
                if let Ok(mut sources) = self.sources.lock() {
                    sources.insert(class_name_key(qname), Source::file(f.clone(), mime));
                }
                return Ok(Some(f));
            }
        }
        Ok(None)
    }

    /// `SourcePath.hasDefinition(QName)` (`:179-214`): `hits`/`misses`
    /// short-circuit; the more-than-one error is caught per directory
    /// (`:207-209`) and the scan continues.
    #[must_use]
    pub fn has_definition(&self, qname: &str) -> bool {
        let key = class_name_key(qname);
        if self.misses.lock().is_ok_and(|m| m.contains(&key)) {
            return false;
        }
        if self.hits.lock().is_ok_and(|h| h.contains(&key)) {
            return true;
        }
        let rel = qname_to_relpath(qname);
        let rel_str = rel.to_string_lossy().into_owned();
        for dir in &self.directories {
            // `catch (CompilerException ex) {}` (`:207-209`): a
            // duplicate in this directory just moves on.
            if let Ok(Some(_)) = find_file_in_directory(dir, &rel_str, &self.mime_types, &self.dirs)
            {
                if let Ok(mut hits) = self.hits.lock() {
                    hits.insert(key);
                }
                return true;
            }
        }
        if let Ok(mut misses) = self.misses.lock() {
            misses.insert(key);
        }
        false
    }

    /// `SourcePath.hasPackage` (`:165-177`) over `hasDirectory`
    /// (`:216-235`): the empty package counts; otherwise the package
    /// directory must exist under some source-path directory, with the
    /// NO_DIR cache consulted first (`:226-232`).
    #[must_use]
    pub fn has_package(&self, package: &str) -> bool {
        if package.is_empty() {
            return true;
        }
        let relative = package.replace('.', "/");
        for dir in &self.directories {
            let full_path = format!("{dir}/{relative}");
            let cached_no_dir = self
                .dirs
                .lock()
                .ok()
                .and_then(|cache| cache.get(&full_path).cloned())
                .is_some_and(|value| value == SourcePath::NO_DIR);
            if cached_no_dir {
                continue;
            }
            let result = Path::new(dir).join(&relative).is_dir();
            if let Ok(mut cache) = self.dirs.lock() {
                cache.insert(
                    full_path.clone(),
                    if result {
                        full_path
                    } else {
                        SourcePath::NO_DIR.to_string()
                    },
                );
            }
            if result {
                return true;
            }
        }
        false
    }

    /// `SourcePath.resolve(String)` (`:246-264`, the
    /// `SinglePathResolver` face): a leading-slash path is searched
    /// under each source-path directory (slash stripped); anything
    /// else is not this resolver's business.
    #[must_use]
    pub fn resolve_path(&self, path: &str) -> Option<PathBuf> {
        let relative = path.strip_prefix('/')?;
        for dir in &self.directories {
            let candidate = Path::new(dir).join(relative);
            if candidate.exists() {
                return Some(candidate);
            }
        }
        None
    }

    /// Resolve a QName dependency to a compilable [`Source`], mirroring
    /// `SourcePathBase.findSource` (`:373-420`) minus the compilation
    /// unit adjustments (no unit is attached at this layer): `misses`
    /// short-circuits (`:375-378`), `sources` hits are reused while the
    /// file exists (`:392-396`), and a total miss is recorded
    /// (`:414-417`). The more-than-one error, which Java propagates
    /// out of `findSource`, surfaces here as a miss without being
    /// cached (the typed error is available from [`SourcePath::find_file`]).
    #[must_use]
    pub fn resolve_source(&self, qname: &str) -> Option<Source> {
        let key = class_name_key(qname);
        if self.misses.lock().is_ok_and(|m| m.contains(&key)) {
            return None;
        }
        let cached = self
            .sources
            .lock()
            .ok()
            .and_then(|sources| sources.get(&key).cloned());
        if let Some(source) = cached {
            let exists = source.file_path.as_deref().is_some_and(Path::is_file)
                || Path::new(&source.name).is_file();
            if exists {
                return Some(source);
            }
            if let Ok(mut sources) = self.sources.lock() {
                sources.remove(&key);
            }
        }
        match self.find_file(qname) {
            Ok(Some(path)) => {
                let mime = mime_for_path(&path)?.to_string();
                Some(Source::file(path, mime))
            }
            Ok(None) => {
                if let Ok(mut misses) = self.misses.lock() {
                    misses.insert(key);
                }
                None
            }
            Err(_) => None,
        }
    }
}

/// Java `File.getParent()` string form (`FileUtil.java:528,552`):
/// everything before the last separator, `""` at the root, `None`
/// for a bare name.
fn java_parent(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches('/');
    let trimmed = if trimmed.is_empty() { path } else { trimmed };
    trimmed.rfind('/').map(|i| trimmed[..i].to_string())
}

/// `FileUtil.isSubdirectoryOf(File, List)` (`FileUtil.java:521-536`):
/// the first index whose canonical directory prefix-matches `path`
/// in either direction (parents must differ), or `None` for Java's
/// `-1`. `path` itself is compared as given (Java
/// `pathFile.toString()` `:523` — absolute in the Java pipeline, so
/// Rust callers with verbatim config entries pass the canonical
/// absolute form), each directory canonicalized (`:526`).
#[must_use]
pub fn is_subdirectory_of_index(path: &str, directories: &[String]) -> Option<usize> {
    let path_parent = java_parent(path);
    for (j, dir) in directories.iter().enumerate() {
        let dir_canon = canonical_or_absolute(dir);
        if path_parent == java_parent(&dir_canon) {
            continue;
        }
        if (path.len() > dir_canon.len() && path.starts_with(&dir_canon))
            || (dir_canon.len() > path.len() && dir_canon.starts_with(path))
        {
            return Some(j);
        }
    }
    None
}

/// `FileUtil.isSubdirectoryOf(String, VirtualFile[])` (`:544-558`):
/// one-way variant (only `path` under `dir` counts), both sides raw.
#[must_use]
pub fn is_subdirectory_of_str_index(directory: &str, directories: &[String]) -> Option<usize> {
    let dir_parent = java_parent(directory);
    for (j, dir) in directories.iter().enumerate() {
        if dir_parent == java_parent(dir) {
            continue;
        }
        if directory.len() > dir.len() && directory.starts_with(dir.as_str()) {
            return Some(j);
        }
    }
    None
}

/// `FileUtil.getCanonicalFile` (`:346-356`): canonical form, falling
/// back to the absolute file.
fn canonical_or_absolute(path: &str) -> String {
    let p = Path::new(path);
    std::fs::canonicalize(p).map_or_else(|_| absolutize(p), |c| c.to_string_lossy().into_owned())
}
