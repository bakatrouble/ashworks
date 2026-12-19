//! `abc-emit`: AS3 AST -> ABC bytes emitter (the `abc` crate split
//! in FLEX-288; the codec/model/merge/optimizer/verify halves live
//! in `abc-core`). Depends on `abc-core` for the pool/opcode/reader
//! surface it encodes against, and on `asc-parser` for the AST.

pub mod emitter;
pub mod instr_ir;

pub use emitter::{
    EmitError, EmitStats, Emitter, emit_program, emit_program_with, emit_program_with_placeholders,
};
