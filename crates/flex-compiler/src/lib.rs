//! `flex-compiler`: the stable library API over the Flex pipelines.
//!
//! [`compile`] takes a typed [`Project`] and returns
//! `Result<CompileOutput, Diagnostics>` — the same real compile the
//! `mxmlc`/`compc` CLIs run (this crate wraps `mxmlc_cli::cli::run` /
//! `compc_cli::run`, it does not fork the pipeline), so tools,
//! `build.rs` scripts, and tests embed the compiler without shelling
//! out. [`compile_argv`] is the argv-level seam for existing argv
//! consumers (`flex-cli` delegates through it).
//!
//! Inventory, design rationale, consumer wiring, and the remaining
//! decisions (LSP full-compile context, watch seam, typed codes on
//! the text path) live in `docs/workflow/flex13-library-api.md`.

mod compile;
mod diagnostics;
mod project;

pub use compile::{CompileOutput, compile, compile_argv};
pub use diagnostics::{
    Diagnostic, Diagnostics, INVALID_PROJECT_CODE, OUTPUT_UNREADABLE_CODE, Severity,
};
pub use project::{Project, TargetKind};

/// Crate identifier, mirroring the Java package family it wraps.
pub const CRATE_NAME: &str = "flex-compiler";
