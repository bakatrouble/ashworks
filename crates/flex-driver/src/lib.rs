//! `flex-driver`: the `CompilerAPI` driver and shared
//! compilation state (extracted from `flex-compiler-core`
//! in FLEX-289 part 2; see `docs/workflow/arch-review-project.md`
//! section 4a).
//!
//! Java counterparts: `flex2.compiler.CompilerAPI` (driver:
//! `batch1`/`batch2` stages over `CompilationUnit`s), `Source`,
//! `SourceList`, `SourcePath`, `SymbolTable`, `CompilerContext`,
//! the persistent incremental cache, `flex2.tools.PreLink` +
//! `PostLink`, `flex2.tools.WebTierAPI` (sub-compiler wiring),
//! `flex2.compiler.SubCompiler` (phase contract), and
//! `flex2.compiler.util.Benchmark`.
//!
//! Pipeline: `Source` → `CompilationUnit` → per-language adapter
//! ([`adapters`]: ASC, MXML, CSS, FXG, I18n, SWC) implementing the
//! [`SubCompiler`] phase contract → resolve/prelink symbol tables
//! ([`resolve`], [`prelink`]) → [`codegen`] → [`LinkInput`] handoff
//! to `flex-linker`. [`Driver`] runs the stages (sequentially or on
//! the job pool the caller configures), the persistent cache under
//! `cache*` modules serves incremental rebuilds, and [`watch`]
//! drives watch-mode recompilation. Transcoders and SWC reading
//! live in their own crates (`flex-media`, `flex-swc`); this crate
//! reaches them through the [`SubCompiler`] and [`SourceResolver`]
//! seams rather than depending on their internals.

pub use flex_resolve::abc_emit;
pub mod adapters;
mod api;
mod benchmark;
mod cache;
mod cache_codec;
mod cache_external;
mod cache_hash;
mod cache_lock;
mod cache_ops;
mod cache_parse;
mod cache_payload;
mod cache_probe;
mod cache_refs;
mod cache_store;
pub use flex_prelink::codegen;
mod driver;
pub(crate) use flex_resolve::implements;
mod placeholders;
pub use flex_prelink::prelink;
pub use flex_resolve::resolve;
pub(crate) use flex_resolve::resolve_state;
pub mod structdiag;
pub(crate) use flex_resolve::pool;
pub(crate) use flex_resolve::source;
pub(crate) use flex_resolve::symbol_table;
pub(crate) use flex_resolve::unit;
pub mod watch;

pub use adapters::{FxgAdapter, I18nAdapter, SwcAdapter};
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
pub use driver::next_source::{MAX_BUDGET, calculate_budget, select_targets};
pub use driver::{Driver, LinkInput, MAX_EXTRA_SOURCE_ROUNDS, MAX_PRELINK_ROUNDS};
pub use flex_as3::adapters::{
    AscAdapter, CssAdapter, MxmlAdapter, STANDARD_EXTERNS, included_file_paths, seed_factory_stubs,
};
pub use flex_resolve::config::{CompileConfig, CompileError, SubCompilerFailureKind};
pub use flex_resolve::implements::{
    fill_implements_entry_ordinals, implements_entry_ordinals, implements_interfaces,
};
pub use flex_resolve::source::{
    GeneratedKind, Source, SourceList, SourcePath, SourceResolver, decode_source_text,
};
pub use flex_resolve::unit::{
    Assets, CompilationUnit, CompilerContext, DefKind, Definition, Defs, Dependency, Deps,
    Diagnostic, Diags, GeneratedArtifact, LicensedClassReq, UnitAsset, UnitEmbed, UnitEmbedClass,
    UnitImage,
};
pub use flex_resolve::workflow::Workflow;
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
pub use symbol_table::{SymbolIndex, SymbolTable};
