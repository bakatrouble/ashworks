//! Compiled-library harvests beyond superclass chains: namespace
//! definition values (`mx.core.mx_internal` → its URI), `[SkinPart]`
//! members per class, and interface class names. All read the same
//! lazily built [`abc_core::catalog::ClassCatalog`] over one
//! `library.swf` (FLEX-296); first entry wins when the driver
//! merges maps across libraries.

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};

use super::chains::ChainsError;

/// Build the class catalog of one `library.swf` image: decompress,
/// collect ABC payloads in tag order, decode through the unified
/// model. Undecodable payloads are skipped (historical reader
/// behaviour). One build serves every harvest projection.
#[must_use]
pub fn class_catalog_from_library_swf(swf_bytes: &[u8]) -> abc_core::catalog::ClassCatalog {
    let Ok(dec) = flex_swf::limits::decompress_swf_checked(swf_bytes) else {
        return abc_core::catalog::ClassCatalog::default();
    };
    let Ok(movie) = swf::parse_swf(&dec) else {
        return abc_core::catalog::ClassCatalog::default();
    };
    let payloads: Vec<&[u8]> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DoAbc2(body) => Some(body.data),
            swf::Tag::DoAbc(bytes) => Some(&bytes[..]),
            _ => None,
        })
        .collect();
    abc_core::catalog::ClassCatalog::from_payloads(&payloads)
}

/// [`class_catalog_from_library_swf`] over a `.swc` path.
pub fn class_catalog_from_swc(path: &Path) -> Result<abc_core::catalog::ClassCatalog, ChainsError> {
    with_library_bytes(path, class_catalog_from_library_swf)
}

/// Freshness key for the process-wide catalog memo: `(mtime secs,
/// len)` from metadata — the `SwcCache` contract plus length, so a
/// same-second rewrite with different content (different size)
/// still misses. `None` parts mean the metadata read failed (the
/// build below then surfaces the real error).
type CatalogKey = (Option<i64>, Option<u64>);

fn catalog_key(path: &Path) -> CatalogKey {
    (
        crate::cache::file_mtime(path),
        std::fs::metadata(path).ok().map(|meta| meta.len()),
    )
}

/// Process-wide memoized catalogs: location → `(key, catalog)`.
/// Every `*_from_swc` harvest used to decompress + decode the same
/// `library.swf` independently (several full catalog builds per SWC
/// per compile); entries are pure functions of the SWC bytes, so
/// sharing one build per location is output-identical. Builds run
/// outside the lock (a concurrent duplicate build is benign and
/// the first inserted entry wins); failures are not memoized.
type CatalogMemo = RwLock<HashMap<String, (CatalogKey, Arc<abc_core::catalog::ClassCatalog>)>>;

fn catalog_memo() -> &'static CatalogMemo {
    static MEMO: OnceLock<CatalogMemo> = OnceLock::new();
    MEMO.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Catalog of the `.swc` at `path`, built once per process-wide
/// `(location, freshness key)` (see [`catalog_memo`]), with an
/// optional on-disk layer ahead of the build (see
/// [`disk_cache_dir`]): repeated compiler processes over the same
/// SDK (the fabricated corpus spawning one compile per case)
/// decode the cached catalog instead of rebuilding it. Errors
/// match [`with_library_bytes`] (open faults and a missing
/// `library.swf` are `Err`; an undecodable SWF payload yields an
/// empty catalog, like [`class_catalog_from_library_swf`]).
pub fn catalog_from_swc(path: &Path) -> Result<Arc<abc_core::catalog::ClassCatalog>, ChainsError> {
    let location = path.to_string_lossy().into_owned();
    let key = catalog_key(path);
    if let Ok(memo) = catalog_memo().read()
        && let Some((hit_key, catalog)) = memo.get(&location)
        && *hit_key == key
    {
        return Ok(Arc::clone(catalog));
    }
    let catalog = if let Some(cached) = disk_read(path) {
        cached
    } else {
        let built = Arc::new(with_library_bytes(path, class_catalog_from_library_swf)?);
        disk_write(path, &built);
        built
    };
    if let Ok(mut memo) = catalog_memo().write() {
        match memo.get(&location) {
            Some((hit_key, hit)) if *hit_key == key => return Ok(Arc::clone(hit)),
            _ => {
                memo.insert(location, (key, Arc::clone(&catalog)));
            }
        }
    }
    Ok(catalog)
}

/// On-disk catalog cache directory: `FLEX_CATALOG_CACHE_DIR` when
/// set and non-empty, else no disk layer (in-memory memo only —
/// the default, so library/test use never writes unasked). The
/// fabricated runner sets it per run so its ~580 compile processes
/// share one warm cache; files are keyed by the SHA-256 of the SWC
/// bytes, so a changed SWC can never hit a stale entry.
fn disk_cache_dir() -> Option<std::path::PathBuf> {
    match std::env::var_os("FLEX_CATALOG_CACHE_DIR") {
        Some(dir) if !dir.is_empty() => Some(std::path::PathBuf::from(dir)),
        _ => None,
    }
}

/// Cache file for one SWC content hash: `<dir>/<sha256>.fcat`.
fn disk_cache_file(path: &Path) -> Option<std::path::PathBuf> {
    let dir = disk_cache_dir()?;
    let bytes = std::fs::read(path).ok()?;
    Some(dir.join(format!("{}.fcat", crate::compute_sha256_hex(&bytes))))
}

/// Decoded disk-cache entry for `path` (`None` on any miss: no
/// cache dir, unreadable SWC/cache file, undecodable bytes).
fn disk_read(path: &Path) -> Option<Arc<abc_core::catalog::ClassCatalog>> {
    let file = disk_cache_file(path)?;
    let bytes = std::fs::read(file).ok()?;
    abc_core::catalog::decode_catalog(&bytes).map(Arc::new)
}

/// Best-effort store of a freshly built catalog. Writes go to a
/// per-process temp file renamed into place, so concurrent
/// compiler processes only ever observe complete entries (the
/// encoded bytes may differ in HashSet order only; every writer
/// encodes the same catalog). All failures are silent misses.
fn disk_write(path: &Path, catalog: &abc_core::catalog::ClassCatalog) {
    let Some(file) = disk_cache_file(path) else {
        return;
    };
    let Some(dir) = file.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let tmp = file.with_extension(format!("fcat.tmp{}", std::process::id()));
    let bytes = abc_core::catalog::encode_catalog(catalog);
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &file);
    }
}

/// Namespace-definition values from one `library.swf`: dotted
/// namespace name (`mx.core.mx_internal`) → URI value, from script
/// traits whose constant value is a namespace.
#[must_use]
pub fn namespace_value_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, String> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    namespace_value_map_from_catalog(&catalog)
}

/// Project namespace-definition values from a built catalog.
#[must_use]
pub fn namespace_value_map_from_catalog(
    catalog: &abc_core::catalog::ClassCatalog,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for (name, uri) in catalog.namespace_values() {
        map.entry(name.clone()).or_insert_with(|| uri.clone());
    }
    map
}

/// [`namespace_value_map_from_library_swf`] over a `.swc` path.
pub fn namespace_value_map_from_swc(path: &Path) -> Result<HashMap<String, String>, ChainsError> {
    Ok(namespace_value_map_from_catalog(&*catalog_from_swc(path)?))
}

/// Merge `other` into `map` (first entry wins).
pub fn merge_namespace_value_maps<S: BuildHasher>(
    map: &mut HashMap<String, String, S>,
    other: HashMap<String, String, S>,
) {
    for (name, uri) in other {
        map.entry(name).or_insert(uri);
    }
}

/// `[SkinPart]` members per class from one `library.swf`: dotted
/// class → `(part name, required)` in trait declaration order.
#[must_use]
pub fn skin_part_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, Vec<(String, bool)>> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    skin_part_map_from_catalog(&catalog)
}

pub(crate) fn skin_part_map_from_catalog(
    catalog: &abc_core::catalog::ClassCatalog,
) -> HashMap<String, Vec<(String, bool)>> {
    let mut map: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    for class in catalog.classes() {
        let Some(dotted) = &class.qname_swc else {
            continue;
        };
        for (local, required) in &class.skin_parts {
            let parts = map.entry(dotted.clone()).or_default();
            if !parts.iter().any(|(name, _)| name == local) {
                parts.push((local.clone(), *required));
            }
        }
    }
    map
}

/// [`skin_part_map_from_library_swf`] over a `.swc` path.
pub fn skin_part_map_from_swc(
    path: &Path,
) -> Result<HashMap<String, Vec<(String, bool)>>, ChainsError> {
    Ok(skin_part_map_from_catalog(&*catalog_from_swc(path)?))
}

/// Merge `other` into `map` (first entry wins per class).
pub fn merge_skin_part_maps<S: BuildHasher>(
    map: &mut HashMap<String, Vec<(String, bool)>, S>,
    other: HashMap<String, Vec<(String, bool)>, S>,
) {
    for (class, parts) in other {
        map.entry(class).or_insert(parts);
    }
}

/// Interface class names (dotted) from one `library.swf`.
#[must_use]
pub fn interface_set_from_library_swf(swf_bytes: &[u8]) -> HashSet<String> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    interface_set_from_catalog(&catalog)
}

pub(crate) fn interface_set_from_catalog(
    catalog: &abc_core::catalog::ClassCatalog,
) -> HashSet<String> {
    let mut set = HashSet::new();
    for class in catalog.classes() {
        if class.is_interface
            && let Some(dotted) = &class.qname_swc
        {
            set.insert(dotted.clone());
        }
    }
    set
}

/// [`interface_set_from_library_swf`] over a `.swc` path.
pub fn interface_set_from_swc(path: &Path) -> Result<HashSet<String>, ChainsError> {
    Ok(interface_set_from_catalog(&*catalog_from_swc(path)?))
}

/// One compiled-library interface: dotted name → declared member names
/// (trait declaration order), direct base interface dotted names, and
/// declared method/getter return-type base names (`"*"` for untyped).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryInterface {
    pub members: Vec<String>,
    pub bases: Vec<String>,
    pub returns: std::collections::HashMap<String, String>,
}

/// Interface member/bases map from one `library.swf`: dotted interface
/// name → declared members and direct base interfaces.
#[must_use]
pub fn interface_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, LibraryInterface> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    interface_map_from_catalog(&catalog)
}

#[must_use]
pub fn interface_map_from_catalog(
    catalog: &abc_core::catalog::ClassCatalog,
) -> HashMap<String, LibraryInterface> {
    let mut map: HashMap<String, LibraryInterface> = HashMap::new();
    for class in catalog.classes() {
        if !class.is_interface {
            continue;
        }
        let Some(dotted) = &class.qname_swc else {
            continue;
        };
        let mut info = LibraryInterface {
            members: class.interface_members.clone(),
            bases: Vec::new(),
            returns: HashMap::new(),
        };
        for (local, ret) in &class.member_returns {
            info.returns
                .entry(local.clone())
                .or_insert_with(|| ret.clone());
        }
        for cand in &class.interface_candidates {
            if !info.bases.contains(cand) {
                info.bases.push(cand.clone());
            }
        }
        map.entry(dotted.clone()).or_insert(info);
    }
    map
}

/// [`interface_map_from_library_swf`] over a `.swc` path.
pub fn interface_map_from_swc(
    path: &Path,
) -> Result<HashMap<String, LibraryInterface>, ChainsError> {
    Ok(interface_map_from_catalog(&*catalog_from_swc(path)?))
}

/// Merge `other` into `map` (first entry wins).
pub fn merge_interface_maps<S: BuildHasher>(
    map: &mut HashMap<String, LibraryInterface, S>,
    other: HashMap<String, LibraryInterface, S>,
) {
    for (name, info) in other {
        map.entry(name).or_insert(info);
    }
}

/// Shared `.swc` → `library.swf` bytes step for the harvest maps.
pub(crate) fn with_library_bytes<R>(
    path: &Path,
    f: impl FnOnce(&[u8]) -> R,
) -> Result<R, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(f(bytes))
}
