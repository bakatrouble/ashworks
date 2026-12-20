// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM2 bytecode walker.
//!
//! Decodes an instruction stream just enough to locate method- and
//! class-index operands for delete+pack remapping (mirrors FFDec's
//! `DAT_METHOD_INDEX` / `DAT_CLASS_INDEX` handling, including the
//! callinterface-as-class quirk).
//!
//! FFDec parity on instruction coverage: `AVM2Code` fills every
//! unregistered opcode slot with a zero-operand `UnknownInstruction` and
//! parsing continues past it, so the walker does the same — unregistered
//! bytes (bare 0x00s mxmlc emits mid-method, Tamarin-internal 0x5C,
//! pre-0x4C-era gaps) decode as single bytes. Stopping at the first
//! unknown would strand the rest of the body in an unmapped tail (stale
//! pool refs, stale branch targets — Ruffle VerifyError #1021). The walk
//! ends only on end-of-stream mid-instruction, which FFDec likewise
//! ignores ("lookupswitch obfuscation, ignore").
//! This is what makes the transplant as tolerant as FFDec's own
//! `-importScript` on real-world ABCs.
//!
//! Operand reading lives in [`crate::codec::decode`]; this walker only
//! projects the decoded model back to wire offsets.
use crate::codec::{decode, insn_width};
use ash_abc_core::operands::{PoolDomain, Width};

/// A remappable operand found in a method body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperandRef {
    /// The opcode this operand belongs to (needed to single out e.g.
    /// `newfunction` 0x40 during closure computation).
    pub op: u8,
    /// Byte offset of the operand within the code buffer.
    pub offset: usize,
    /// Current u30 value.
    pub value: u32,
    /// Constant-pool domain. `Method`/`Class` are remap targets;
    /// `Unsupported` (version-gated numerics) must never be remapped.
    pub pool: PoolDomain,
}

/// Walk `code`, returning pool-indexed operands. `minor` selects the
/// opcode table variant (our toolchain: 46.16). Unregistered opcodes
/// decode as single bytes (FFDec `UnknownInstruction` parity) and the
/// walk continues; it ends only on end-of-stream mid-instruction.
///
/// Two deliberate consequences of sharing `decode`:
/// - A truncated final instruction is not decoded, so none of its operands
///   are reported. Those bytes stay verbatim in the model tail and are
///   never remapped, so a ref there could not be fixed anyway (FFDec
///   ignores them too).
/// - `offset` is the position in the canonical (shortest LEB128) encoding
///   of the preceding instructions; an overlong U30 in the input shifts
///   later offsets. Callers use it only to order diagnostics.
#[must_use]
pub fn scan_operands(code: &[u8], minor: u16) -> Vec<OperandRef> {
    let model = decode(code, minor);
    let mut refs = Vec::new();
    let mut pos: usize = 0;
    for ins in &model.insns {
        let mut cur = pos + 1;
        for o in &ins.ops {
            let len = match o.width {
                Width::U8 | Width::S8 => 1,
                Width::S24 => 3,
                Width::U30 | Width::S16 | Width::Cases => ash_abc_core::Reader::u30_len(o.value),
            };
            if o.width == Width::U30 && o.pool != PoolDomain::Raw {
                refs.push(OperandRef {
                    op: ins.op,
                    offset: cur,
                    value: o.value,
                    pool: o.pool,
                });
            }
            cur += len;
        }
        pos += insn_width(ins);
    }
    refs
}
