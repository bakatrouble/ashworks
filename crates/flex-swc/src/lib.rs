//! `flex-swc`: `flex2.compiler.swc.*` — `SwcArchive`,
//! `SwcCache`, `SwcGroup`, catalog reader, digest, versions.
//!
//! Read-path spike: open `.swc` ZIPs, parse `catalog.xml`
//! (libraries/scripts defs+deps, mod dates, versions, files), expose
//! archive/cache/group lookup, verify `library.swf` via `flex-swf`.
//! Write path: [`write`] ports `CatalogWriter` + `Swc.save` (catalog bytes,
//! `library.swf` tags and ZIP assembly).

pub mod archive;
pub mod asi;
pub mod cache;
pub mod catalog;
mod catalog_cache;
pub mod chains;
pub mod context;
pub mod digest;
pub mod group;
pub mod harvest;
pub mod library;
pub mod member_data;
pub mod member_merge;
pub mod member_tables;
pub mod metadata_entries;
pub mod metadata_maps;
pub mod types;
pub mod write;

pub use archive::{ArchiveError, CATALOG_XML, LIBRARY_SWF, LibraryError, SwcArchive};
pub use asi::{BadCrc, validate_extra};
pub use cache::{CacheError, CachedSwc, SwcCache};
pub use catalog::{
    COMPILER_LIB_VERSION, CatalogError, apply_version_backfills, compare_lib_versions,
    compare_versions, is_newer_lib_version, is_newer_lib_version_with_compare_major,
    lib_version_older_than, parse_catalog_xml, parse_catalog_xml_strict,
};
pub use catalog_cache::{catalog_cache_dir, note_catalog_cache_dir, resolve_catalog_cache_dir};
pub use chains::{
    ChainsError, ancestor_chain, dotted_super, dynamic_classes_from_catalog,
    dynamic_classes_from_library_swf, dynamic_classes_from_swc, merge_superclass_maps,
    superclass_map_from_catalog, superclass_map_from_library_swf, superclass_map_from_swc,
};
pub use context::{ContextError, DefHit, FileRef, Linkage, MappingConflict, SwcContext};
pub use digest::{
    DigestVerdict, RslConfig, RslEntry, collect_all_rsl_links, compute_sha256_hex,
    create_digest_hash_value, is_signed_rsl_url, verify_library_digest, verify_rsl_entries,
};
pub use group::{DefOwner, SwcGroup};
pub use harvest::{
    LibraryInterface, catalog_from_swc, class_catalog_from_library_swf, class_catalog_from_swc,
    interface_map_from_catalog, interface_map_from_library_swf, interface_map_from_swc,
    interface_set_from_library_swf, interface_set_from_swc, merge_interface_maps,
    merge_namespace_value_maps, merge_skin_part_maps, namespace_value_map_from_catalog,
    namespace_value_map_from_library_swf, namespace_value_map_from_swc,
    skin_part_map_from_library_swf, skin_part_map_from_swc,
};
pub use library::{LibraryIndexError, LibrarySwfIndex};
pub use member_data::{
    ImplementsMap, LibraryMember, LibraryMemberKind, MemberInfoMap, MemberReturns,
    implements_and_bases_from_catalog, implements_and_bases_from_library_swf,
    implements_and_bases_from_swc, member_data_from_catalog, member_data_from_library_swf,
    member_data_from_swc, member_info_from_catalog, member_info_from_library_swf,
    member_info_from_swc,
};
pub use member_merge::{
    merge_implements_maps, merge_interface_base_maps, merge_member_info_maps,
    merge_member_return_maps,
};
pub use member_tables::{
    LibraryMemberTables, member_tables_from_library_swf, member_tables_from_swc,
    merge_member_tables,
};
pub use metadata_entries::{
    class_effect_triggers_from_library_swf, class_effect_triggers_from_swc,
    class_inheriting_styles_from_library_swf, class_inheriting_styles_from_swc,
    class_styles_from_library_swf, class_styles_from_swc, effect_trigger_from_items,
    inheriting_style_from_items, style_from_items,
};
pub use metadata_maps::{
    SwcClassMetadata, accessibility_map_from_library_swf, class_metadata_all_from_library_swf,
    class_metadata_all_from_swc, class_metadata_map_from_library_swf, class_metadata_map_from_swc,
    class_metadata_presence_from_library_swf, class_metadata_presence_from_swc,
    mixin_classes_from_library_swf, mixin_classes_from_swc, resource_bundle_map_from_library_swf,
};
pub use types::{
    DEFAULT_AS3_METADATA, Digest, SwcCatalog, SwcComponent, SwcDependency, SwcFeatures,
    SwcFileEntry, SwcLibrary, SwcScript, UnknownFeature, Versions,
};
pub use write::{
    CatalogComponent, CatalogFile, CatalogInput, CatalogScript, DIGEST_NPE_TEXT, ExportArchive,
    ExportError, OrderedCatalog, OrderedLibrary, OrderedScript, assemble_archive,
    assemble_archive_with_payloads, library_script_payloads, library_swf,
    library_swf_with_payloads, minimal_abc, parse_catalog_ordered, persist_export, render,
    render_export_catalog, set_library_digest,
};

/// Read misses on the resolved pool (order-preserving;
/// `jobs == 1` = pool of one worker, `jobs == 0` = rayon
/// default; pool-build failure panics immediately — no
/// retry, no inline fallback, FLEX-253).
/// (`cache` module's read seam; lives here for the layout cap.)
pub(crate) fn read_misses(
    paths: &[std::path::PathBuf],
    miss: &[usize],
    jobs: usize,
) -> Vec<Result<(archive::SwcArchive, types::SwcCatalog), cache::CacheError>> {
    use rayon::prelude::*;
    let threads = if jobs == 0 {
        0
    } else {
        jobs.min(miss.len().max(1))
    };
    cached_pool(threads).install(|| {
        miss.par_iter()
            .map(|&i| cache::read_catalog_at(&paths[i]))
            .collect()
    })
}

/// Process-wide rayon pool cache (mirrors the compiler-core
/// slice-13 cache): one pool per thread count, reused across
/// cache loads instead of a fresh build per `load_recursive`
/// call (FLEX-266). Build failure panics immediately — no
/// retry, no fallback, no inline (FLEX-253).
#[expect(
    clippy::expect_used,
    reason = "FLEX-253: pool build failure is a hard internal error, never a retry or inline fallback"
)]
fn cached_pool(threads: usize) -> std::sync::Arc<rayon::ThreadPool> {
    use std::collections::HashMap;
    use std::sync::{Arc, LazyLock, Mutex};
    static POOLS: LazyLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Ok(map) = POOLS.lock()
        && let Some(pool) = map.get(&threads)
    {
        return Arc::clone(pool);
    }
    let pool = Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("FLEX-253: thread pool build failed; refusing inline fallback"),
    );
    if let Ok(mut map) = POOLS.lock() {
        map.insert(threads, Arc::clone(&pool));
    }
    pool
}
