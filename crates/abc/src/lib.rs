//! `abc`: facade re-exporting `abc-core` (codec, structured model,
//! merge, optimizer, verify) and `abc-emit` (the AS3 AST -> ABC
//! emitter) at their original public paths (split in FLEX-288).
//! New code should depend on `abc-core` and/or `abc-emit`
//! directly; this crate exists so downstream `abc::...` paths keep
//! working unchanged.

pub use abc_core::{
    catalog, constant_pool, merge, model, op, operands, optimizer, reader, structured, verify,
};
pub use abc_emit::emitter;

pub use abc_core::{
    ConstantPool, DEFAULT_KEEP_METADATA, EffectiveMode, Error, IrError, MAJOR_DEFAULT,
    MINOR_DEFAULT, MINOR_WITH_DECIMAL, MergeError, MergeOptions, Multiname, OptimizeConfig,
    OptimizeOutcome, OptimizePass, OptimizeReport, OptimizeSkip, PassSelection, Reader,
    SectionCounts, TreeShakeRoots, UnifiedAbc, UnknownOptimizePass, VerifyError, VerifyReport,
    Writer, default_keep_metadata, merge_abcs, verify_abc, verify_body,
};
pub use abc_emit::{
    EmitError, EmitStats, Emitter, emit_program, emit_program_with, emit_program_with_placeholders,
};
