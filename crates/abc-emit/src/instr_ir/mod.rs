//! Symbolic instruction IR (R4 first slice, FLEX-329; see
//! `docs/workflow/rascal-vs-flex-architecture.md` section 10, item R4).
//!
//! Rascal's codegen emits a symbolic action list and encodes it in a
//! separate pass (`as2_codegen.rs`, `swf.rs` `ActionEncoder` in
//! Rascal); this module is the AS3 analogue for one subtree: leaf
//! expressions. [`Instr`] operands are symbolic (literal values,
//! register numbers, [`LabelId`]s), never pool indices; [`encode`]
//! resolves them against an [`abc_core::constant_pool::ConstantPool`]
//! with the same first-reference dedup the emitter's `PoolBuilder`
//! applies, so re-encoding a lowered leaf into a clone of the pool
//! the old byte path used reproduces its bytes exactly. The default
//! emitter path is untouched: nothing here runs unless a caller
//! asks, which is the dual-run safety property the R4 scope
//! requires ("no behavior change on the default path").
//!
//! [`Display`] for [`Instr`] is the text dump form (one instruction
//! per line via [`dump`]); the golden fixtures under
//! `tests/unit/fixtures/instr_ir/` pin it.
//!
//! Scope of this slice: null/bool/undefined/number/string literals,
//! `this`/`super` and parenthesized leaves ([`lower_leaf`]), plus
//! `Jump`/`Label` control markers so the encoder's label patching
//! is exercised now rather than retrofitted. Member access, calls,
//! locals by name and every non-leaf shape decline with
//! [`EmitError::UnsupportedInstrLeaf`]; later R4 slices widen the
//! subtree.

#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "ABC u30 pool indices and s24 displacements are bounded by the AVM2 encoding; mirrors emitter/mod.rs"
)]

mod encode;
mod lower;

pub use encode::{encode, encode_fragment};
pub use lower::lower_leaf;

use crate::emitter::EmitError;

/// Symbolic branch target. Ids are caller-assigned (the emitter's
/// `Asm` labels are dense `usize`s; the IR keeps them opaque so a
/// future facts-driven lowering is not tied to emission order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LabelId(pub u32);

impl std::fmt::Display for LabelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "L{}", self.0)
    }
}

/// One closed symbolic instruction. Literal operands carry values,
/// not pool indices; [`encode`] applies the emitter's existing
/// ladders (int byte/short/pool, double NaN/integral/pool) so the
/// byte result matches the direct path.
#[derive(Clone, Debug, PartialEq)]
pub enum Instr {
    /// `pushundefined` (also the `Error` expression leaf).
    PushUndefined,
    /// `pushnull`.
    PushNull,
    /// `pushtrue` / `pushfalse`.
    PushBool(bool),
    /// `pushnan`.
    PushNan,
    /// Signed integer value; encodes on the byte/short/int ladder.
    PushInt(i32),
    /// Unsigned integer value (`pushuint`, pool-indexed).
    PushUint(u32),
    /// IEEE-754 double by raw bits (`pushdouble`, pool-indexed);
    /// bits (not `f64`) so NaN payloads survive a round trip.
    PushDouble(u64),
    /// Decimal128 pool value by exact bytes (`pushdecimal`).
    PushDecimal([u8; 16]),
    /// String literal (`pushstring`, pool-indexed).
    PushString(String),
    /// Local register load by number (`getlocal` family).
    GetLocal(u32),
    /// Branch-target marker (emits no bytes itself).
    Label(LabelId),
    /// Unconditional branch (`jump`, s24 displacement).
    Jump(LabelId),
}

impl std::fmt::Display for Instr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PushUndefined => f.write_str("pushundefined"),
            Self::PushNull => f.write_str("pushnull"),
            Self::PushBool(true) => f.write_str("pushtrue"),
            Self::PushBool(false) => f.write_str("pushfalse"),
            Self::PushNan => f.write_str("pushnan"),
            Self::PushInt(v) => write!(f, "pushint {v}"),
            Self::PushUint(v) => write!(f, "pushuint {v}"),
            Self::PushDouble(bits) => write!(f, "pushdouble {}", f64::from_bits(*bits)),
            Self::PushDecimal(bytes) => {
                f.write_str("pushdecimal ")?;
                for b in bytes {
                    write!(f, "{b:02x}")?;
                }
                Ok(())
            }
            Self::PushString(s) => write!(f, "pushstring {s:?}"),
            Self::GetLocal(r) => write!(f, "getlocal {r}"),
            Self::Label(id) => write!(f, "{id}:"),
            Self::Jump(id) => write!(f, "jump {id}"),
        }
    }
}

/// Text dump: one instruction per line (`Display` per [`Instr`]),
/// no trailing newline. This is the golden-fixture format.
#[must_use]
pub fn dump(instrs: &[Instr]) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for (i, instr) in instrs.iter().enumerate() {
        if i > 0 {
            let _ = writeln!(out);
        }
        let _ = write!(out, "{instr}");
    }
    out
}

/// Error type alias for IR lowering/encoding failures (the shared
/// emitter error, so callers handle one type).
pub type Result<T> = std::result::Result<T, EmitError>;
