//! `flex-driver`: the `CompilerAPI` driver and shared
//! compilation state (extracted from `flex-compiler-core`).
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
//! [`ash_resolve::api::SubCompiler`] phase contract → resolve/prelink
//! symbol tables (`ash_resolve::resolve`, `ash_prelink::prelink`) →
//! `ash_prelink::codegen` → [`LinkInput`] handoff
//! to `flex-linker`. [`Driver`] runs the stages (sequentially or on
//! the job pool the caller configures), the persistent cache under
//! `cache*` modules serves incremental rebuilds, and [`watch`]
//! drives watch-mode recompilation. Transcoders and SWC reading
//! live in their own crates (`flex-media`, `flex-swc`); this crate
//! reaches them through the `ash_resolve::api::SubCompiler` and
//! `ash_resolve::SourceResolver` seams rather than depending on
//! their internals.

pub(crate) use ash_resolve::abc_emit;
pub mod adapters;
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
pub(crate) use ash_prelink::codegen;
mod driver;
pub(crate) use ash_resolve::implements;
mod placeholders;
mod progress;
pub(crate) use ash_resolve::resolve;
pub(crate) use ash_resolve::resolve_state;
pub mod structdiag;
pub(crate) use ash_resolve::pool;
pub(crate) use ash_resolve::source;
pub(crate) use ash_resolve::symbol_table;
pub(crate) use ash_resolve::unit;
pub mod watch;

pub use adapters::{FxgAdapter, I18nAdapter, SwcAdapter};
pub(crate) use ash_resolve::api::{
    CompilerSlot, PreCompileExtension, PreCompileInputs, PreLink, Stage, SubCompiler,
};
pub(crate) use ash_resolve::config::{CompileConfig, CompileError, SubCompilerFailureKind};
pub(crate) use ash_resolve::mime;
pub(crate) use ash_resolve::source::{GeneratedKind, Source, SourcePath, decode_source_text};
pub(crate) use ash_resolve::unit::{
    CompilationUnit, Definition, Dependency, Diagnostic, LicensedClassReq, UnitAsset, UnitEmbed,
    UnitEmbedClass, UnitImage,
};
pub use benchmark::{
    Benchmark, BenchmarkClock, InstantClock, NullBenchmark, RecordingBenchmark, TimingBenchmark,
    benchmark_details_level, benchmark_details_value,
};
pub use cache::{Freshness, IncrementalCache};
pub use cache_ops::{CacheDirSize, CachePrunePolicy, PruneReport};
pub use cache_store::{CacheStats, PersistentCache};
pub use driver::next_source::{MAX_BUDGET, calculate_budget, select_targets};
pub use driver::{Driver, LinkInput, MAX_EXTRA_SOURCE_ROUNDS, MAX_PRELINK_ROUNDS};
pub use placeholders::{placeholder_holders, record_generate_census};
pub use progress::{BuildPhase, BuildProgressSink, NoopBuildProgressSink};
pub(crate) use resolve_state::MultiName;
pub(crate) use symbol_table::{SymbolIndex, SymbolTable};
