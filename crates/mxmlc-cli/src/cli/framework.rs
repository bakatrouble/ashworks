use std::path::{Path, PathBuf};

use flex_compiler_core::{SwcLibpath, SymbolTable, is_external_qname};
use flex_config::TokenContext;

use super::args::Args;
use crate::movie::{self, meta};
use crate::staging;

/// True when `dep` needs no error: player/framework external, SWC- or
/// unit-defined (either QName fold), or a bare base name qualified through a
/// same-unit wildcard/explicit import (`extends MovieClip` +
/// `import flash.display.*`, the basicLoader shape).
pub(crate) fn dep_satisfied(
    dep: &str,
    unit_imports: &[&str],
    symbols: &SymbolTable,
    units: &[flex_compiler_core::CompilationUnit],
) -> bool {
    if is_external_qname(dep) || symbols.lookup(dep).is_some() {
        return true;
    }
    // SWC seeding stores both `a.b:C` and `a.b.C`; accept either fold.
    let colon = dep.replace('.', ":");
    let dotted = dep.replace(':', ".");
    if symbols.lookup(&colon).is_some() || symbols.lookup(&dotted).is_some() {
        return true;
    }
    // Defined by another unit in this compile.
    if units
        .iter()
        .flat_map(|other| other.definitions.iter())
        .any(|def| def == dep || def.replace(':', ".") == dotted)
    {
        return true;
    }
    // Bare base name covered by a wildcard/explicit import whose qualified
    // form is external or SWC-known.
    if !dep.contains('.') && !dep.contains(':') {
        for import in unit_imports {
            let candidate = if import.ends_with(".*") {
                format!("{}{}", &import[..import.len() - 1], dep)
            } else if import.rsplit(['.', ':']).next() == Some(dep) {
                (*import).to_string()
            } else {
                continue;
            };
            if is_external_qname(&candidate)
                || symbols.lookup(&candidate).is_some()
                || symbols.lookup(&candidate.replace('.', ":")).is_some()
            {
                return true;
            }
        }
    }
    false
}

/// Link-side framework inputs: the SWC cache plus the merged
/// [`flex_swc::SwcContext`] with linkage roles, and the first-wins
/// [`flex_swc::SwcGroup`] handle.
///
/// Mirrors the `CompilerSwcContext.load` slice the linker needs:
/// `library-path` SWCs link, player/air globals are type-check-only
/// (extern). RSL SWCs link statically (`static-link-runtime-shared-libraries`
/// defaults to true in `flex-config.xml`), so they keep `Library` linkage.
pub(crate) struct FrameworkInputs {
    pub(crate) cache: flex_swc::SwcCache,
    pub(crate) ctx: flex_swc::SwcContext,
    pub(crate) group: flex_swc::SwcGroup,
    /// Extern-seeding scripts `(modtime, defs)` in catalog order over
    /// the extern locations (playerglobal/airglobal/dynamic RSLs) —
    /// the `<ext>` dump-order seed (see `flex_linker::ext_java_order`).
    pub(crate) extern_seed: Vec<(i64, Vec<String>)>,
}

/// `true` for the type-check-only globals (player/air), by SWC file name.
fn is_extern_swc(location: &str) -> bool {
    let file = location
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(location)
        .to_ascii_lowercase();
    file.contains("playerglobal") || file.contains("airglobal")
}

/// Parse CLI `-runtime-shared-library-path` values (`swc,rsl-url[,failover…]`)
/// into [`RslEntry`]s (layered over the config entries for static linking).
pub(crate) fn parse_cli_rsls(values: &[String]) -> Vec<staging::RslEntry> {
    let mut out = Vec::new();
    for value in values {
        for piece in value.split(';') {
            let mut parts = piece.split(',').map(str::trim);
            let Some(swc) = parts.next().filter(|s| !s.is_empty()) else {
                continue;
            };
            out.push(staging::RslEntry {
                swc: swc.to_string(),
                urls: parts
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect(),
            });
        }
    }
    out
}

/// Fold the CLI movie flags into [`movie::MovieOverrides`] (invalid values
/// are config errors — `error:` + exit 2 — like the other CLI/config
/// rejections; `[SWF(...)]` and config-file layers apply later in
/// [`movie::resolve_movie_settings`]).
pub(crate) fn movie_overrides(args: &Args) -> Result<movie::MovieOverrides, String> {
    let mut overrides = movie::MovieOverrides::default();
    if let Some(network) = args.use_network {
        overrides.use_network = Some(network);
    }
    if let Some(pair) = &args.default_size {
        let pieces = split_pair(pair);
        let (Some(raw_w), Some(raw_h)) = (pieces.first(), pieces.get(1)) else {
            return Err("invalid -default-size: expected <width> <height>".to_string());
        };
        let width = meta::parse_dim(raw_w)
            .ok_or_else(|| format!("invalid -default-size width '{raw_w}': expected 1..=4096"))?;
        let height = meta::parse_dim(raw_h)
            .ok_or_else(|| format!("invalid -default-size height '{raw_h}': expected 1..=4096"))?;
        overrides.size = Some((width, height));
    }
    if let Some(raw) = &args.default_background_color {
        overrides.background = Some(
            meta::parse_color(raw)
                .ok_or_else(|| format!("invalid -default-background-color '{raw}'"))?,
        );
    }
    if let Some(pair) = &args.default_script_limits {
        let pieces = split_pair(pair);
        let (Some(raw_depth), Some(raw_time)) = (pieces.first(), pieces.get(1)) else {
            return Err(
                "invalid -default-script-limits: expected <max-recursion-depth> <max-execution-time>"
                    .to_string(),
            );
        };
        let depth: u16 = meta::parse_positive(raw_depth)
            .and_then(|v| u16::try_from(v).ok())
            .ok_or_else(|| {
                format!("invalid -default-script-limits max-recursion-depth '{raw_depth}'")
            })?;
        let time: u16 = meta::parse_positive(raw_time)
            .and_then(|v| u16::try_from(v).ok())
            .ok_or_else(|| {
                format!("invalid -default-script-limits max-execution-time '{raw_time}'")
            })?;
        overrides.script_limits = Some((depth, time));
    }
    if let Some(raw) = &args.default_frame_rate {
        overrides.frame_rate = Some(
            meta::parse_positive(raw)
                .ok_or_else(|| format!("invalid -default-frame-rate '{raw}'"))?,
        );
    }
    overrides.metadata = super::meta_flags::metadata_overrides(args);
    Ok(overrides)
}

/// Split a `<a> <b>` pair that may arrive as one comma-separated value
/// (`=0,60`) or two space-separated values.
fn split_pair(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        for piece in value.split([',', ' ', '\t', '\n']) {
            let piece = piece.trim();
            if !piece.is_empty() {
                out.push(piece.to_string());
            }
        }
    }
    out
}

/// Resolve RSL SWC paths (flexlib-anchored like other config entries).
/// Missing files are skipped quietly — the linker only needs what exists,
/// and an unreferenced RSL never affects the closure.
pub(crate) fn rsl_swc_paths(entries: &[staging::RslEntry], flexlib: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in entries {
        let resolved = crate::staging::paths::resolve_entry(&entry.swc, flexlib);
        let path = PathBuf::from(&resolved);
        if (path.is_file() || path.is_dir()) && !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// Load `${flexlib}/libs` (one level) plus extra SWC files/directories
/// (theme SWCs, RSL SWCs, locale RB dirs) into a link-side SWC context.
///
/// Dynamic RSL SWCs (`extern_swcs`, from `getRslExcludedLibraries`) enter
/// with `External` linkage: type-check-only, never linked (the runtime
/// loads them instead). Everything else links with `Library` linkage;
/// player/air globals are always extern.
///
/// Missing/unreadable lib dirs are not fatal (hermetic runs): `None` keeps
/// the old placeholder-only link. Symbol seeding walks the first-wins
/// [`flex_swc::SwcGroup::iter_defs`] handle — never `CachedSwc.catalog`.
pub(crate) fn load_framework_inputs(
    tokens: &TokenContext,
    extra_swc_paths: &[PathBuf],
    extern_swc_paths: &[PathBuf],
) -> Option<FrameworkInputs> {
    let libs = Path::new(&tokens.flexlib).join("libs");
    let has_libs = libs.is_dir();
    if !has_libs && extra_swc_paths.is_empty() && extern_swc_paths.is_empty() {
        return None;
    }
    let mut cache = flex_swc::SwcCache::new();
    // The whole-tree scan holds hundreds of SWCs; the 66-entry LRU would
    // evict mid-scan and force re-reads during closure resolution.
    cache.max_entries = None;
    let mut locations: Vec<String> = Vec::new();
    // Locations that came from dynamic RSL SWCs (extern linkage).
    let mut extern_locations: Vec<String> = Vec::new();
    if has_libs {
        // One level only, like `SwcCache.getSwcs` (never the whole tree).
        if let Ok(libs_locs) = cache.load_path(&libs) {
            locations.extend(libs_locs);
        }
    }
    let mut load_extra = |extra: &PathBuf, is_extern: bool| {
        // Exploded SWC directories (a dir holding `catalog.xml` directly,
        // reference `SwcDirectoryArchive`) load as one archive; plain
        // dirs scan one level for `*.swc` (`SwcCache.getSwcs`), files
        // load directly.
        if extra.is_dir() && extra.join(flex_swc::CATALOG_XML).is_file() {
            if let Ok(loc) = cache.load(extra) {
                if !locations.contains(&loc) {
                    locations.push(loc.clone());
                }
                if is_extern && !extern_locations.contains(&loc) {
                    extern_locations.push(loc);
                }
            }
            return;
        }
        // Locale dirs (`locale/<loc>`) skip AIR-only bundle SWCs.
        if is_locale_dir(extra) {
            load_locale_dir(&mut cache, extra, &mut locations);
            return;
        }
        // One level for plain dirs (`SwcCache.load_path` scans a dir or
        // loads a single archive); exploded dirs took the branch above.
        if (extra.is_dir() || extra.is_file())
            && let Ok(locs) = cache.load_path(extra)
        {
            for loc in locs {
                if !locations.contains(&loc) {
                    locations.push(loc.clone());
                }
                if is_extern && !extern_locations.contains(&loc) {
                    extern_locations.push(loc);
                }
            }
        }
    };
    for extra in extra_swc_paths {
        load_extra(extra, false);
    }
    for extra in extern_swc_paths {
        load_extra(extra, true);
    }
    if locations.is_empty() {
        return None;
    }
    let group = flex_swc::SwcGroup::from_cache(&cache, &locations);
    let assignments: Vec<(String, flex_swc::Linkage)> = locations
        .iter()
        .map(|loc| {
            let linkage = if is_extern_swc(loc) || extern_locations.contains(loc) {
                flex_swc::Linkage::External
            } else {
                flex_swc::Linkage::Library
            };
            (loc.clone(), linkage)
        })
        .collect();
    let ctx = flex_swc::SwcContext::build(&cache, &assignments);
    let mut extern_seed: Vec<(i64, Vec<String>)> = Vec::new();
    for loc in &extern_locations {
        let Some(swc) = cache.get(loc) else {
            continue;
        };
        let mut libs: Vec<_> = swc.catalog.libraries.iter().collect();
        libs.sort_by(|left, right| left.0.cmp(right.0));
        for (_, lib) in libs {
            for script in &lib.scripts {
                extern_seed.push((script.modtime, script.defs.clone()));
            }
        }
    }
    Some(FrameworkInputs {
        cache,
        ctx,
        group,
        extern_seed,
    })
}

/// Seed the driver symbol table from the first-wins group handle (both
/// `a.b:C` and `a.b.C` folds, like `SwcLibpath::seed_symbols` but without
/// re-walking `CachedSwc.catalog`).
pub(crate) fn seed_symbols_from_group(
    symbols: &mut SymbolTable,
    group: &flex_swc::SwcGroup,
) -> usize {
    let mut count = 0;
    for (def, owner) in group.iter_defs() {
        symbols.define(def, &owner.swc_location);
        symbols.define(&def.replace(':', "."), &owner.swc_location);
        count += 1;
    }
    count
}

/// Load every framework SWC under `${flexlib}/libs` (recursive) and seed the
/// driver symbol table, mirroring the `CompilerSwcContext` side of
/// `resolveInheritance`. Missing/unreadable lib dirs are not fatal: external
/// (`flash.*`/`mx.*`/`spark.*`) references are still accepted as externs at
/// link time, and the gap is honest about which defs came from where.
pub(crate) fn seed_framework_symbols(
    symbols: &mut SymbolTable,
    tokens: &TokenContext,
) -> Option<SwcLibpath> {
    let libs = Path::new(&tokens.flexlib).join("libs");
    if !libs.is_dir() {
        return None;
    }
    match SwcLibpath::load_flat(std::slice::from_ref(&libs)) {
        Ok(libpath) => {
            libpath.seed_symbols(symbols);
            Some(libpath)
        }
        Err(_) => None,
    }
}

/// A `locale/<loc>` library directory (its SWCs skip AIR-only bundles).
fn is_locale_dir(dir: &Path) -> bool {
    dir.is_dir()
        && dir
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "locale")
}

/// Load the non-AIR SWCs of one locale directory, one level, sorted.
fn load_locale_dir(cache: &mut flex_swc::SwcCache, dir: &Path, locations: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        let is_swc = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("swc"));
        if !is_swc || crate::staging::locale::is_air_only_swc(&path) {
            continue;
        }
        if let Ok(locs) = cache.load_path(&path) {
            for loc in locs {
                if !locations.contains(&loc) {
                    locations.push(loc);
                }
            }
        }
    }
}
