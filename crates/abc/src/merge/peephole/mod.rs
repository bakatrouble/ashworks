//! Encoder peephole (`macromedia.abc.Encoder` with `enablePeepHole`, run by
//! `PostLink.merge` when `optimize` is on).
//!
//! The reference rewrites each opcode as it is emitted: every `OP_*` method
//! looks at the last few emitted opcodes (`opat`), may delete them again
//! (`rewind`) or change them in place (`setOpcodeAt`), and then emits its own
//! opcode, or nothing at all. A jump target clears that window, so no rule
//! crosses a target. Pass 1 (this module) makes every decision and records the
//! byte position of each target and branch end (`BytecodeBuffer3.mapOffsets`);
//! pass 2 (`remap`) writes the branch offsets from those positions.
//!
//! Targets follow `Decoder`: labels, exception boundaries, and branch or
//! switch targets already seen when the decoder reaches the target position
//! (the target set is rebuilt per pass).

mod rules;

use std::collections::{HashMap, HashSet};

use super::operands::{operand_shape, Operand};
use super::parse::{Instr, OperandValue};
use super::remap::operand_len;
use super::MergeError;

/// One emitted instruction after the peephole.
pub(crate) struct Emitted {
    pub(crate) opcode: u8,
    pub(crate) resolved: Vec<(OperandValue, u32)>,
    pub(crate) raw: Vec<u8>,
    pub(crate) orig_s24: Vec<i32>,
    /// Encoded length in bytes (opcode included).
    pub(crate) size: usize,
}

/// Result of pass 1: emitted instructions in order, the byte position of
/// every recorded old position, and the merged body length.
pub(crate) struct Peep {
    pub(crate) ops: Vec<Emitted>,
    pub(crate) maps: HashMap<usize, usize>,
    pub(crate) len: usize,
    window: Vec<usize>,
    cursor: usize,
    targets: HashSet<usize>,
}

/// Input for one decoded instruction: the parsed form and its resolved
/// operands (merged pool, method and class indices).
pub(crate) struct Cur<'a> {
    pub(crate) instr: &'a Instr,
    pub(crate) res: &'a [(OperandValue, u32)],
}

impl Emitted {
    pub(crate) fn new(
        opcode: u8,
        resolved: Vec<(OperandValue, u32)>,
        raw: Vec<u8>,
        orig_s24: Vec<i32>,
    ) -> Self {
        let size = 1 + operand_len(&resolved, &raw);
        Self {
            opcode,
            resolved,
            raw,
            orig_s24,
            size,
        }
    }
}

/// Byte encoding of a `u30` (minimal, like `Writer::write_u30`).
pub(crate) fn u30_bytes(v: u32) -> Vec<u8> {
    let mut w = crate::reader::Writer::new();
    w.write_u30(v);
    w.into_inner()
}

/// Decode the first `u30` of an opaque operand (`0` when absent).
pub(crate) fn raw_u30(raw: &[u8]) -> u32 {
    let mut value = 0u32;
    for (i, b) in raw.iter().take(5).enumerate() {
        value |= u32::from(b & 0x7f) << (7 * i);
        if b & 0x80 == 0 {
            break;
        }
    }
    value
}

impl Peep {
    fn new() -> Self {
        Self {
            ops: Vec::new(),
            maps: HashMap::new(),
            len: 0,
            window: Vec::new(),
            cursor: 0,
            targets: HashSet::new(),
        }
    }

    /// Emit one instruction (`beginop`): returns its index.
    pub(crate) fn begin(&mut self, e: Emitted) -> usize {
        self.window.push(self.ops.len());
        if self.window.len() > 8 {
            self.window.remove(0);
        }
        self.cursor += e.size;
        self.ops.push(e);
        self.ops.len() - 1
    }

    fn entry(&self, i: usize) -> Option<usize> {
        if (1..=self.window.len()).contains(&i) {
            self.window.get(self.window.len() - i).copied()
        } else {
            None
        }
    }

    /// Opcode of the `i`-th most recent emitted instruction (`0` if none).
    pub(crate) fn opat(&self, i: usize) -> u8 {
        self.entry(i).map_or(0, |idx| self.ops[idx].opcode)
    }

    /// Single-byte operand of the `i`-th most recent instruction, signed.
    pub(crate) fn byte_at(&self, i: usize) -> i32 {
        self.entry(i)
            .and_then(|idx| self.ops[idx].raw.first().copied())
            .map_or(0, |b| i32::from(b as i8))
    }

    /// Integer operand of the `i`-th most recent instruction: the resolved
    /// multiname index for pool operands, the `u30` otherwise.
    pub(crate) fn int_at(&self, i: usize) -> u32 {
        let Some(idx) = self.entry(i) else {
            return 0;
        };
        let op = &self.ops[idx];
        match op.resolved.first() {
            Some((OperandValue::PoolIndex(_, _), value)) => *value,
            _ => raw_u30(&op.raw),
        }
    }

    /// Rewrite the opcode of the `i`-th most recent instruction in place.
    pub(crate) fn set_opcode_at(&mut self, i: usize, opcode: u8) {
        if let Some(idx) = self.entry(i) {
            self.ops[idx].opcode = opcode;
        }
    }

    /// Delete the last `n` emitted instructions (`rewind`).
    pub(crate) fn rewind(&mut self, n: usize) {
        for _ in 0..n {
            let Some(idx) = self.window.pop() else {
                break;
            };
            if idx + 1 == self.ops.len() {
                if let Some(op) = self.ops.pop() {
                    self.cursor -= op.size;
                }
            }
        }
    }

    /// Jump target at `old`: record the current position and clear the
    /// window (`Encoder.target`).
    fn target(&mut self, old: usize) {
        self.maps.insert(old, self.cursor);
        self.window.clear();
    }
}

/// Run pass 1 over one body's decoded instructions. `rewrite` selects the
/// peephole rules (`enablePeepHole`); without it every instruction is
/// emitted as decoded, but targets and layout are still computed.
pub(crate) fn run(
    instrs: &[Instr],
    resolved: &[Vec<(OperandValue, u32)>],
    exception_points: &[usize],
    rewrite: bool,
) -> Result<Peep, MergeError> {
    let mut peep = Peep::new();
    // `Opcodes.addTarget` for every exception boundary, before the decode.
    peep.targets.extend(exception_points.iter().copied());
    for (instr, res) in instrs.iter().zip(resolved) {
        let pos = instr.old_start;
        if instr.opcode == crate::op::OP_LABEL {
            peep.targets.insert(pos);
        }
        if peep.targets.contains(&pos) {
            peep.target(pos);
        }
        if !instr.keep {
            continue;
        }
        let cur = Cur { instr, res };
        match operand_shape(instr.opcode)? {
            Operand::Branch => {
                if let Some((OperandValue::BranchTarget(t), _)) = res.first() {
                    peep.targets.insert(*t);
                }
            }
            Operand::Switch => {
                for (value, _) in res {
                    if let OperandValue::BranchTarget(t) = value {
                        peep.targets.insert(*t);
                    }
                }
            }
            _ => {}
        }
        if rewrite {
            rules::visit(&mut peep, &cur);
        } else {
            rules::plain(&mut peep, &cur);
        }
    }
    peep.len = peep.cursor;
    Ok(peep)
}
