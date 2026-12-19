//! `abc-core`: `macromedia.abc` codec (the `abc` crate split in
//! FLEX-288; the AS3 AST -> ABC emitter lives in `abc-emit`).
//!
//! Constant-pool + full-file section-walk decode with round-trip
//! re-encode, the structured model, `merge`, the `optimizer`, and
//! the bytecode verifier. No frontend dependency: this crate never
//! consumes an AS3 AST.

pub mod abc;
pub mod constant_pool;
pub mod merge;
pub mod model;
pub mod op;
pub mod operands;
pub mod optimizer;
pub mod reader;
pub mod structured;
pub mod verify;

pub use abc::{AbcFile, MAJOR_DEFAULT, MINOR_DEFAULT};
pub use constant_pool::{ConstantPool, MINOR_WITH_DECIMAL, Multiname};
pub use merge::{
    DEFAULT_KEEP_METADATA, MergeError, MergeOptions, default_keep_metadata, merge_abcs,
};
pub use model::{
    Abc as UnifiedAbc, ClassIdx, MetadataIdx, MethodIdx, MultinameIdx, NsIdx, NsSetIdx,
    SectionCounts, StringIdx,
};
pub use optimizer::{
    EffectiveMode, IrError, OptimizeConfig, OptimizeOutcome, OptimizePass, OptimizeReport,
    OptimizeSkip, PassSelection, TreeShakeRoots, UnknownOptimizePass,
};
pub use reader::{Error, Reader, Writer};
pub use verify::{VerifyError, VerifyReport, verify_abc, verify_body};
