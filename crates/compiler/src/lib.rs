//! `flex-compiler`: the stable library API over the Flex pipelines.
//!
//! [`compile`] takes a typed [`Project`] and returns
//! `Result<CompileOutput, Diagnostics>` — the same real compile the
//! `mxmlc`/`compc` CLIs run (this crate owns the `mxmlc`/`compc`
//! orchestration modules, [`mxmlc::cli::run`] / [`compc::run`]), so tools,
//! `build.rs` scripts, and tests embed the compiler without shelling
//! out. [`compile_argv`] is the argv-level seam for existing argv
//! consumers; [`compile_typed`] runs the pipelines directly from
//! parsed config groups .
//!
//! Inventory, design rationale, consumer wiring, and the remaining
//! decisions (LSP full-compile context, watch seam, typed codes on
//! the text path) live in.

pub mod as2;
pub mod compc;
pub mod mxmlc;

pub use as2::{As2Project, compile_as2};

mod compile;
mod compile_api;
pub(crate) mod compile_api_artifacts;
mod diagnostics;
mod project;

/// The crate's rayon pool helper (the implementation lives in
/// `ash_cli_kit::pool`, shared with the kit-based tools;
/// orchestration call sites use `crate::build_pool` /
/// `crate::resolve_threads`).
pub(crate) use ash_cli_kit::pool::{build_pool, resolve_threads};

pub use ash_driver::{BuildPhase, BuildProgressSink};
pub use compile::{CompileOutput, compile, compile_argv};
pub use compile_api::{
    Artifact, ArtifactKind, CompileConfig, CompileRequest, CompileResult, ProgressSink,
    compile_typed,
};
pub use diagnostics::{
    Diagnostic, Diagnostics, INVALID_PROJECT_CODE, INVALID_REQUEST_CODE, OUTPUT_UNREADABLE_CODE,
    Severity, parse_text_diagnostics,
};
pub use project::{Project, TargetKind};
