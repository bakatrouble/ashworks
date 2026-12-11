//! `flex-swc`: `flex2.compiler.swc.*` — `SwcArchive`,
//! `SwcCache`, `SwcGroup`, catalog reader, digest, versions.
//!
//! Read-path spike: open `.swc` ZIPs, parse `catalog.xml`
//! (libraries/scripts defs+deps, mod dates, versions, files), expose
//! archive/cache/group lookup, verify `library.swf` via `flex-swf`.
//! Write path (` Swc.save` / `CatalogWriter`) stays future work.

pub mod archive;
pub mod asi;
pub mod cache;
pub mod catalog;
pub mod chains;
pub mod context;
pub mod digest;
pub mod group;
pub mod library;
pub mod names;
pub mod types;

pub use archive::{ArchiveError, LibraryError, SwcArchive, CATALOG_XML, LIBRARY_SWF};
pub use asi::{validate_extra, BadCrc};
pub use cache::{CacheError, CachedSwc, SwcCache};
pub use catalog::{
    apply_version_backfills, compare_lib_versions, is_newer_lib_version, lib_version_older_than,
    parse_catalog_xml, parse_catalog_xml_strict, CatalogError, COMPILER_LIB_VERSION,
};
pub use chains::{
    ancestor_chain, dotted_super, merge_superclass_maps, superclass_map_from_library_swf,
    superclass_map_from_swc, ChainsError,
};
pub use context::{ContextError, DefHit, FileRef, Linkage, MappingConflict, SwcContext};
pub use digest::{
    collect_all_rsl_links, compute_sha256_hex, create_digest_hash_value, is_signed_rsl_url,
    verify_library_digest, verify_rsl_entries, DigestVerdict, RslConfig, RslEntry,
};
pub use group::{DefOwner, SwcGroup};
pub use library::{LibraryIndexError, LibrarySwfIndex};
pub use types::{
    Digest, SwcCatalog, SwcComponent, SwcDependency, SwcFeatures, SwcFileEntry, SwcLibrary,
    SwcScript, UnknownFeature, Versions, DEFAULT_AS3_METADATA,
};

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-swc";

/// Placeholder entry point for future SWC writing.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
