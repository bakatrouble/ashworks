//! Source-path and SWC-libpath dependency discovery (`SourcePath` port).

use std::path::{Path, PathBuf};

use super::is_wildcard_spec;
use crate::{CompilationUnit, Source, SourcePath, SymbolTable};

/// MIME for a discovered file extension. `None` means "not compilable here"
/// (media/transcoder territory, never `SubCompiler` input — except FXG,
/// which the `FxgAdapter` compiles like the reference `FXGCompiler`).
#[must_use]
pub fn mime_for_path(path: &Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("as") => Some(crate::mime::AS),
        Some("mxml") => Some(crate::mime::MXML),
        Some("css") => Some(crate::mime::CSS),
        Some("abc") => Some(crate::mime::ABC),
        Some("fxg") => Some(crate::mime::FXG),
        _ => None,
    }
}

/// `com.example.Foo` / `com:example:Foo` / `com/example/Foo` → `com/example/Foo`.
#[must_use]
pub fn qname_to_relpath(qname: &str) -> PathBuf {
    let dotted = qname.replace(':', ".");
    PathBuf::from(dotted.replace('.', "/"))
}

// `SourcePath` file search (`findFile` overloads, `hasPackage`,
// `hasDefinition`, caches) lives in `super::sourcepath`.

/// SWC libpath: loaded archives + first-SWC-wins definition index.
///
/// Mirrors the `CompilerSwcContext` slice the driver needs: `SwcCache` load +
/// `SwcGroup` lookup, plus bulk seeding of the driver [`SymbolTable`].
#[derive(Debug, Clone)]
pub struct SwcLibpath {
    cache: flex_swc::SwcCache,
    group: flex_swc::SwcGroup,
    locations: Vec<String>,
    /// Worker count for directory loads, propagated into the cache
    /// at load time (FLEX-1 slice 1); `1` is the serial baseline.
    jobs: usize,
}

impl Default for SwcLibpath {
    fn default() -> Self {
        SwcLibpath {
            cache: flex_swc::SwcCache::default(),
            group: flex_swc::SwcGroup::default(),
            locations: Vec::new(),
            jobs: 1,
        }
    }
}

impl SwcLibpath {
    /// Set the worker count for subsequent directory loads
    /// (`load_one` on a directory, `load_flat*`/`load_all*` via the
    /// `*_with_jobs` constructors); `0` normalizes to `1` (serial).
    /// Already-loaded entries are untouched.
    pub fn set_jobs(&mut self, jobs: usize) {
        self.jobs = jobs.max(1);
        self.cache.set_jobs(self.jobs);
    }

    /// Current worker count for directory loads (always `>= 1`).
    #[must_use]
    pub fn jobs(&self) -> usize {
        self.jobs
    }

    /// Builder form of [`SwcLibpath::set_jobs`].
    #[must_use]
    pub fn with_jobs(mut self, jobs: usize) -> Self {
        self.set_jobs(jobs);
        self
    }
    /// Locations of the loaded SWCs, in load order.
    #[must_use]
    pub fn locations(&self) -> &[String] {
        &self.locations
    }

    /// Recursively load every `*.swc` under `dirs` (mirrors the framework
    /// `libs/` + `locale/` tree scan; `*-generated.swc` skipped by the cache).
    /// Kept for whole-tree verification; the driver and linker use
    /// one-level scans (see below).
    pub fn load_all(dirs: &[PathBuf]) -> Result<Self, String> {
        Self::load_all_with_jobs(dirs, 1)
    }

    /// [`SwcLibpath::load_all`] with an explicit worker count for
    /// the per-directory scans (FLEX-1 slice 1; results identical
    /// for every `jobs` value).
    pub fn load_all_with_jobs(dirs: &[PathBuf], jobs: usize) -> Result<Self, String> {
        let mut libpath = SwcLibpath::default().with_jobs(jobs);
        for dir in dirs {
            let loaded = libpath
                .cache
                .load_recursive(dir)
                .map_err(|err| format!("swc libpath scan {}: {err}", dir.display()))?;
            libpath.locations.extend(loaded);
        }
        libpath.group = flex_swc::SwcGroup::from_cache(&libpath.cache, &libpath.locations);
        Ok(libpath)
    }

    /// Load one level of `*.swc` per dir (mirrors `SwcCache.getSwcs`:
    /// "we don't want to snarf an entire directory tree, just a single
    /// level"). This is the driver/linker's framework load; the recursive
    /// [`SwcLibpath::load_all`] stays for whole-tree verification.
    pub fn load_flat(dirs: &[PathBuf]) -> Result<Self, String> {
        Self::load_flat_with_jobs(dirs, 1)
    }

    /// [`SwcLibpath::load_flat`] with an explicit worker count for
    /// the per-directory scans (FLEX-1 slice 1; results identical
    /// for every `jobs` value).
    pub fn load_flat_with_jobs(dirs: &[PathBuf], jobs: usize) -> Result<Self, String> {
        let mut libpath = SwcLibpath::default().with_jobs(jobs);
        for dir in dirs {
            let loaded = libpath
                .cache
                .load_path(dir)
                .map_err(|err| format!("swc libpath scan {}: {err}", dir.display()))?;
            libpath.locations.extend(loaded);
        }
        libpath.group = flex_swc::SwcGroup::from_cache(&libpath.cache, &libpath.locations);
        Ok(libpath)
    }

    /// Load one `.swc` file (or exploded directory holding `catalog.xml`)
    /// into the libpath. Exploded directories (a dir containing
    /// `catalog.xml` directly, like `SwcDirectoryArchive`) load as one
    /// archive; other directories scan one level for `*.swc`.
    /// Failures surface the underlying [`flex_swc::CacheError`] so callers
    /// can render reference-shaped `SwcNotLoaded` diagnostics.
    pub fn load_one(&mut self, path: &Path) -> Result<(), flex_swc::CacheError> {
        // Directory scans (`load_path` below) honor the jobs knob;
        // single-archive loads are unaffected.
        self.cache.set_jobs(self.jobs);
        if path.is_dir() && path.join(flex_swc::CATALOG_XML).is_file() {
            let location = path.to_string_lossy().into_owned();
            if !self.locations.contains(&location) {
                self.cache.load(path)?;
                self.locations.push(location);
                self.group = flex_swc::SwcGroup::from_cache(&self.cache, &self.locations);
            }
            return Ok(());
        }
        let loaded = self.cache.load_path(path)?;
        for loc in loaded {
            if !self.locations.contains(&loc) {
                self.locations.push(loc);
            }
        }
        self.group = flex_swc::SwcGroup::from_cache(&self.cache, &self.locations);
        Ok(())
    }

    /// Bulk-load a run of single-archive paths (files / exploded
    /// dirs) through the jobs-aware cache bulk loader, continuing
    /// past per-path failures exactly like repeated [`load_one`]
    /// calls. Returns the count of paths that loaded (hits count).
    fn load_bulk_run(&mut self, run: &[PathBuf]) -> usize {
        self.cache.set_jobs(self.jobs);
        let mut loaded = 0;
        for loc in self.cache.load_many(run).into_iter().flatten() {
            loaded += 1;
            if !self.locations.contains(&loc) {
                self.locations.push(loc);
            }
        }
        if loaded > 0 {
            self.group = flex_swc::SwcGroup::from_cache(&self.cache, &self.locations);
        }
        loaded
    }

    /// Load many paths with the per-path semantics of repeated
    /// [`load_one`] calls (a failure skips that path only, locations
    /// dedup in input order, hits count), but file runs read through
    /// the bulk parallel loader honoring `jobs` (slice 3a). Plain
    /// directories keep the serial `load_one` scan at their position,
    /// so insertion/eviction order is identical for every `jobs`.
    pub fn load_many(&mut self, paths: &[PathBuf]) -> usize {
        self.cache.set_jobs(self.jobs);
        let mut loaded = 0;
        let mut run: Vec<PathBuf> = Vec::new();
        for path in paths {
            if path.is_dir() {
                loaded += self.load_bulk_run(&run);
                run.clear();
                loaded += usize::from(self.load_one(path).is_ok());
            } else {
                run.push(path.clone());
            }
        }
        loaded += self.load_bulk_run(&run);
        loaded
    }

    #[must_use]
    pub fn swc_count(&self) -> usize {
        self.group.swc_count()
    }

    /// Borrow one loaded SWC by its location (version gating, digest joins).
    #[must_use]
    pub fn cache_location(&self, location: &str) -> Option<&flex_swc::CachedSwc> {
        self.cache.get(location)
    }

    /// First-SWC-wins lookup, accepting `mx.controls:Button` and
    /// `mx.controls.Button`. The group's own fold only helps colon-stored
    /// defs queried in colon form, so dot-form queries are also tried
    /// through the `QName` colon form (mirrors `SwcLibrary.getSymbol`).
    #[must_use]
    pub fn lookup_def(&self, id: &str) -> Option<&flex_swc::DefOwner> {
        self.group.lookup_def(id).or_else(|| {
            self.group
                .lookup_def(&flex_ids::QName::parse_any(id).colon().to_string())
        })
    }

    /// Seed every catalog definition into the driver symbol table
    /// (both `a.b:C` and `a.b.C` forms). Returns the definition count.
    /// Mirrors the SWC-context side of `resolveInheritance`.
    pub fn seed_symbols(&self, symbols: &mut SymbolTable) -> usize {
        let mut count = 0;
        for loc in &self.locations {
            let Some(swc) = self.cache.get(loc) else {
                continue;
            };
            for lib in swc.catalog.libraries.values() {
                for script in &lib.scripts {
                    for def in &script.defs {
                        symbols.define(def, loc);
                        symbols.define(&def.replace(':', "."), loc);
                        count += 1;
                    }
                }
            }
        }
        count
    }
}

/// Does `source` already provide `qname`? Compares dotted file paths
/// (`com/example/Foo.as` provides `com.example.Foo`) and bare stems.
fn source_provides(source: &Source, qname: &str) -> bool {
    let normalized = source.name.replace('\\', "/");
    let trimmed = normalized
        .strip_suffix(".as")
        .or_else(|| normalized.strip_suffix(".mxml"))
        .or_else(|| normalized.strip_suffix(".css"))
        .or_else(|| normalized.strip_suffix(".fxg"))
        .unwrap_or(&normalized);
    let dotted = trimmed.replace(['/', ':'], ".");
    let want = qname.replace(':', ".");
    dotted == want || dotted.ends_with(&format!(".{want}")) || trimmed == want
}

/// Canonical-path equality with a plain-string fast path (include-set
/// paths are canonicalized at harvest; staging candidates may not be).
fn same_file(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (
        std::path::Path::new(a).canonicalize(),
        std::path::Path::new(b).canonicalize(),
    ) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Collect QName dependencies not yet satisfied by `sources`, `symbols`,
/// or the SWC libpath, and resolveable to new [`Source`]s.
///
/// Mirrors the `resolveInheritance` pull (`SourceList` / `SourcePath` / SWC):
/// satisfied deps are skipped, source-path hits become new sources, the rest
/// stay missing (the driver keeps the spike's quiet behavior; a strict
/// "unable to resolve" error is a noted gap).
#[must_use]
pub fn discover_missing_sources(
    units: &[CompilationUnit],
    sources: &[Source],
    symbols: &SymbolTable,
    source_path: Option<&SourcePath>,
    swc: Option<&SwcLibpath>,
) -> Vec<Source> {
    let mut missing = Vec::new();
    for unit in units {
        for dep in &unit.deps.list {
            let dep_owned = dep.name.dotted().to_string();
            let dep: &str = &dep_owned;
            // Wildcard specs are stale (pre-per-use) input, never file
            // discoveries: no file is literally named `*`.
            if is_wildcard_spec(dep) {
                continue;
            }
            if symbols.lookup(dep).is_some() {
                continue;
            }
            if swc.is_some_and(|lib| lib.lookup_def(dep).is_some()) {
                continue;
            }
            if sources
                .iter()
                .chain(missing.iter())
                .any(|source| source_provides(source, dep))
            {
                continue;
            }
            let Some(path) = source_path.as_ref() else {
                continue;
            };
            // `CompilerAPI.findDefinition` (`:3230-3268`) searches the
            // source path before the SWC context, so a staged source
            // file wins even when its package uses a framework prefix
            // (`spark.views.styleTest.ADVStyleTestEvent`). A miss stays
            // a miss; external framework names are SWC-satisfied above.
            // Files this unit splices in via `include "…"` are part of
            // the unit itself (the reference records them with
            // `Source.addFileIncludes`, `SyntaxTreeEvaluator.java:178`,
            // never as compilation units), so a dependency they
            // satisfy in-file never stages their file.
            if let Some(resolved) = path.resolve_source(dep)
                && !unit
                    .file_includes
                    .iter()
                    .any(|inc| same_file(inc, &resolved.name))
                && !sources
                    .iter()
                    .chain(missing.iter())
                    .any(|source| source.name == resolved.name)
            {
                missing.push(resolved);
            }
        }
    }
    missing
}
