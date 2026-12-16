//! `flex-compiler-core`: `CompilerAPI` driver skeleton.
//!
//! Java counterparts: `flex2.compiler.CompilerAPI` (driver: `batch1`/`batch2`),
//! `CompilationUnit`, `Source`, `SourceList`, `SourcePath`, `SymbolTable`,
//! `CompilerContext`, `PersistenceStore` (incremental cache), `PreLink`
//! (interface), `flex2.tools.PreLink` + `PostLink`, `flex2.tools.WebTierAPI`
//! (sub-compiler wiring), `flex2.compiler.SubCompiler` (phase contract),
//! `flex2.compiler.util.Benchmark`.
//!
//! Scope: pipeline skeleton only — `Source` → `CompilationUnit` →
//! sub-compiler dispatch order → link-input handoff. Sub-compilers
//! (asc/mxml/css/abc/fxg/i18n), transcoders, SWC I/O, and the linker are
//! NOT implemented here; they plug in via the [`SubCompiler`],
//! [`SourceResolver`], [`PreLink`], and [`LinkInput`] seams documented below.

pub mod abc_emit;
pub mod adapters;
mod api;
mod benchmark;
mod cache;
mod cache_codec;
mod cache_external;
mod cache_hash;
mod cache_lock;
mod cache_mxml_codec;
mod cache_ops;
mod cache_parse;
mod cache_parse_codec;
mod cache_payload;
mod cache_probe;
mod cache_refs;
mod cache_store;
pub mod codegen;
mod config;
mod driver;
mod implements;
mod placeholders;
pub mod prelink;
pub mod resolve;
mod resolve_state;
mod source;
pub mod structdiag;
mod unit;
pub mod watch;
mod workflow;

pub use adapters::{
    AscAdapter, CssAdapter, FxgAdapter, I18nAdapter, MxmlAdapter, STANDARD_EXTERNS, SwcAdapter,
    included_file_paths, seed_factory_stubs,
};
pub use api::{
    CompilerSlot, NoPreLink, PreCompileExtension, PreCompileInputs, PreLink, Stage, SubCompiler,
    mime,
};
pub use benchmark::{
    Benchmark, BenchmarkClock, InstantClock, NullBenchmark, RecordingBenchmark, TimingBenchmark,
    benchmark_details_level, benchmark_details_value,
};
pub use cache::{Freshness, IncrementalCache};
pub use cache_ops::{CacheDirSize, CachePrunePolicy, PruneReport};
pub use cache_store::{CacheStats, PersistentCache};
pub use codegen::PreLinkConfig;
pub use config::{CompileConfig, CompileError, SubCompilerFailureKind};
pub use driver::next_source::{MAX_BUDGET, calculate_budget, select_targets};
pub use driver::{Driver, LinkInput, MAX_EXTRA_SOURCE_ROUNDS, MAX_PRELINK_ROUNDS};
pub use implements::{
    fill_implements_entry_ordinals, implements_entry_ordinals, implements_interfaces,
};
pub use placeholders::{placeholder_holders, record_generate_census};
pub use prelink::DependencyPreLink;
pub use resolve::{
    AbcCache, AbcMemberTables, ClasspathOverlap, MoreThanOneComponent, NamespaceManifests,
    ResourceBundleHit, ResourceBundlePath, SourceHints, SwcLibpath, SymbolCatalog, as_source_hints,
    component_info, component_info_with_sources, component_qname, discover_missing_sources,
    expand_locale_token, expand_path_element, expand_path_list, is_external_qname,
    is_subdirectory_of_index, is_subdirectory_of_str_index, is_wildcard_spec, mime_extension,
    mime_for_path, package_of_namespace_uri, source_class_extent, source_class_info,
};
pub use resolve_state::{MultiName, UnitResolveState};
pub use source::{
    GeneratedKind, Source, SourceList, SourcePath, SourceResolver, decode_source_text,
};
pub use unit::{
    CompilationUnit, CompilerContext, SymbolTable, UnitAsset, UnitEmbed, UnitEmbedClass, UnitImage,
};
pub use workflow::Workflow;

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-compiler-core";

/// Placeholder entry point for the future `CompilerApi::compile`.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
