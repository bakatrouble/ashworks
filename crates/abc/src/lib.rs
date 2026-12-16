//! `abc`: `macromedia.abc` codec + `adobe.abc` optimizer flag.
//!
//! Spike status: constant-pool + full-file section-walk decode with
//! byte-exact re-encode, validated against real `DoAbc2` payloads (see
//! `docs/workflow/spike-abc.md`). The global optimizer is a flag + design
//! doc only (`optimizer`).

pub mod abc;
pub mod constant_pool;
pub mod emitter;
pub mod merge;
pub mod op;
pub mod operands;
pub mod optimizer;
pub mod reader;
pub mod structured;
pub mod verify;

pub use abc::{AbcFile, MAJOR_DEFAULT, MINOR_DEFAULT, SectionCounts};
pub use constant_pool::{ConstantPool, MINOR_WITH_DECIMAL, Multiname};
pub use emitter::{
    EmitError, EmitStats, Emitter, emit_program, emit_program_with, emit_program_with_placeholders,
};
pub use merge::{
    DEFAULT_KEEP_METADATA, MergeError, MergeOptions, default_keep_metadata, merge_abcs,
};
pub use optimizer::{
    EffectiveMode, IrError, OptimizeConfig, OptimizeOutcome, OptimizePass, OptimizeReport,
    OptimizeSkip, PassSelection, TreeShakeRoots, UnknownOptimizePass,
};
pub use reader::{Error, Reader, Writer};
pub use verify::{VerifyError, VerifyReport, verify_abc, verify_body};

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "abc";

/// Placeholder entry point for future ABC pipeline stages.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
