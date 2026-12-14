//! Locale resource-bundle search (`ResourceBundlePath.java`).
//!
//! Java map: ctor `:41-58` (per-locale `rbDirectories` from
//! `CompilerConfiguration.getResourceBundlePathForLocale`, application
//! parent prepended per locale, mime types from the translation format
//! — `PropertyTranslationFormat` registers only `text/properties`,
//! `PropertyTranslationFormat.java:49-57`), `findFile` `:126-167`,
//! `findVirtualFiles` `:179-207`, and the shared `SourcePathBase`
//! `findFile`/`dirs` machinery (`super::sourcepath`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::sourcepath::{
    MoreThanOneComponent, find_file_in_directory, is_subdirectory_of_str_index,
};
use super::sources::qname_to_relpath;
use crate::SourcePath;

/// `ResourceBundlePath.findFile` result (`:129-164`): per-locale file
/// and path-root slots aligned with `locales`, plus the first hit's
/// canonical file name and its directory.
#[derive(Clone, Debug, Default)]
pub struct ResourceBundleHit {
    /// `files[i]` — the bundle file found under `locales[i]`, if any.
    pub files: Vec<Option<PathBuf>>,
    /// `pathRoots[i]` — the directory that produced `files[i]`.
    pub path_roots: Vec<Option<PathBuf>>,
    /// `name` — canonical path of the first locale hit.
    pub name: Option<PathBuf>,
    /// `pathRoot` — the directory of the first locale hit.
    pub path_root: Option<PathBuf>,
}

/// Locale-keyed bundle directories (`ResourceBundlePath`, `:39-61`).
/// The shared `SourcePathBase` caches (`sources`/`dirs`) ride along
/// behind `Arc` like the Java base-class fields (`:354-359`).
#[derive(Clone, Debug)]
pub struct ResourceBundlePath {
    locales: Vec<String>,
    rb_directories: HashMap<String, Vec<String>>,
    mime_types: Vec<String>,
    dirs: Arc<Mutex<HashMap<String, String>>>,
    sources: Arc<Mutex<HashMap<String, ResourceBundleHit>>>,
}

impl Default for ResourceBundlePath {
    fn default() -> Self {
        ResourceBundlePath {
            locales: Vec::new(),
            rb_directories: HashMap::new(),
            mime_types: vec![crate::mime::PROPERTIES.to_string()],
            dirs: Arc::default(),
            sources: Arc::default(),
        }
    }
}

impl ResourceBundlePath {
    /// Mime types from the properties translation format
    /// (`PropertyTranslationFormat.java:49-57`).
    #[must_use]
    pub fn new(locales: Vec<String>, rb_directories: HashMap<String, Vec<String>>) -> Self {
        ResourceBundlePath {
            locales,
            rb_directories,
            ..Self::default()
        }
    }

    /// Replace the bundle mime types (the translation-format slot of
    /// the Java ctor, `:44`).
    #[must_use]
    pub fn with_mime_types(mut self, mime_types: Vec<String>) -> Self {
        self.mime_types = mime_types;
        self
    }

    /// Java ctor body (`:41-58`) over pre-expanded per-locale class
    /// paths: the application parent directory leads each locale list
    /// when it is a directory outside every classpath entry
    /// (`addApplicationParentToSourcePath`, `SourcePath.java:277-288`,
    /// via the one-way `FileUtil.isSubdirectoryOf` string overload),
    /// then only existing directories are kept (`addPathElements`
    /// `:290-323`, overlap allowed here per `ResourceBundlePath:43-44`).
    #[must_use]
    pub fn from_classpaths(
        locales: Vec<String>,
        per_locale: &HashMap<String, Vec<String>>,
        app_parent: Option<&str>,
    ) -> Self {
        let mut rb_directories: HashMap<String, Vec<String>> = HashMap::new();
        for locale in &locales {
            let class_path: &[String] = per_locale.get(locale).map_or(&[], Vec::as_slice);
            let mut directories: Vec<String> = Vec::new();
            if let Some(parent) = app_parent
                && Path::new(parent).is_dir()
                && is_subdirectory_of_str_index(parent, class_path).is_none()
            {
                directories.push(parent.to_string());
            }
            for entry in class_path {
                if Path::new(entry).is_dir() {
                    directories.push(entry.clone());
                }
            }
            rb_directories.insert(locale.clone(), directories);
        }
        Self::new(locales, rb_directories)
    }

    /// `getLocales()` (`:169-172`).
    #[must_use]
    pub fn locales(&self) -> &[String] {
        &self.locales
    }

    /// `getResourceBundlePaths()` (`:174-177`).
    #[must_use]
    pub fn resource_bundle_paths(&self) -> &HashMap<String, Vec<String>> {
        &self.rb_directories
    }

    /// `ResourceBundlePath.findFile` (`:126-167`): for each locale in
    /// order, the first directory holding the bundle wins for that
    /// locale; the first hit overall names the result. The
    /// more-than-one error propagates (Java declares it):
    /// `find_virtual_files` is the swallowing twin.
    pub fn find_file(
        &self,
        class_name: &str,
    ) -> Result<Option<ResourceBundleHit>, MoreThanOneComponent> {
        let rel = qname_to_relpath(class_name);
        let rel_str = rel.to_string_lossy().into_owned();
        let mut hit = ResourceBundleHit {
            files: vec![None; self.locales.len()],
            path_roots: vec![None; self.locales.len()],
            name: None,
            path_root: None,
        };
        let mut any = false;
        for (i, locale) in self.locales.iter().enumerate() {
            let Some(directories) = self.rb_directories.get(locale) else {
                continue;
            };
            for dir in directories {
                if let Some(f) =
                    find_file_in_directory(dir, &rel_str, &self.mime_types, &self.dirs)?
                {
                    any = true;
                    if hit.name.is_none() {
                        hit.path_root = Some(PathBuf::from(dir));
                        hit.name = Some(
                            std::fs::canonicalize(&f)
                                .unwrap_or_else(|_| PathBuf::from(SourcePath::NO_DIR)),
                        );
                    }
                    hit.files[i] = Some(f);
                    hit.path_roots[i] = Some(PathBuf::from(dir));
                    break;
                }
            }
        }
        if any {
            if let Ok(mut sources) = self.sources.lock() {
                sources.insert(class_name.to_string(), hit.clone());
            }
            Ok(Some(hit))
        } else {
            Ok(None)
        }
    }

    /// `findVirtualFiles` (`:179-207`): per-locale first hits with the
    /// more-than-one error swallowed per directory (`:200-202`).
    #[must_use]
    pub fn find_virtual_files(&self, rb_name: &str) -> Vec<Option<PathBuf>> {
        let rel = qname_to_relpath(rb_name);
        let rel_str = rel.to_string_lossy().into_owned();
        let mut files: Vec<Option<PathBuf>> = vec![None; self.locales.len()];
        for (i, locale) in self.locales.iter().enumerate() {
            let Some(directories) = self.rb_directories.get(locale) else {
                continue;
            };
            for dir in directories {
                // `catch (CompilerException ex) {}` (`:200-202`): a
                // duplicate in this directory just moves on.
                if let Ok(Some(f)) =
                    find_file_in_directory(dir, &rel_str, &self.mime_types, &self.dirs)
                {
                    files[i] = Some(f);
                    break;
                }
            }
        }
        files
    }
}
