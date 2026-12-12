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

pub use abc::{AbcFile, SectionCounts, MAJOR_DEFAULT, MINOR_DEFAULT};
pub use constant_pool::{ConstantPool, Multiname, MINOR_WITH_DECIMAL};
pub use emitter::{emit_program, emit_program_with, EmitError, EmitStats, Emitter};
pub use merge::{
    default_keep_metadata, merge_abcs, MergeError, MergeOptions, DEFAULT_KEEP_METADATA,
};
pub use optimizer::OptimizeConfig;
pub use reader::{Error, Reader, Writer};
pub use verify::{verify_abc, verify_body, VerifyError, VerifyReport};

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "abc";

/// Placeholder entry point for future ABC pipeline stages.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
