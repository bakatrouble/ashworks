// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared ABC bytecode codec: decode to an address-tracked model,
//! FFDec-exact branch/exception fixups, canonical re-encode.
//!
//! Used by both the delete compactor (per-operand `setOperand` parity) and
//! the merge engine (per-instruction `setOperands` parity).
use crate::cast;
use ash_abc_core::operands::{self, PoolDomain, Width, is_branch};
use swf::avm2::types::Exception;

#[must_use]
/// A decoded instruction: opcode, current address, operands.
pub struct CodeIns {
    pub op: u8,
    pub addr: i64,
    pub ops: Vec<CodeOp>,
}

pub struct CodeOp {
    pub width: Width,
    pub pool: PoolDomain,
    pub value: u32,
}

pub struct CodeModel {
    pub insns: Vec<CodeIns>,
    /// Bytes after the decoded prefix (truncation mid-instruction only):
    /// preserved verbatim, never remapped. Unregistered opcodes decode as
    /// single bytes (FFDec `UnknownInstruction` parity), so they never
    /// land here.
    pub tail: Vec<u8>,
}

/// Decode the full instruction stream on a little-endian cursor;
/// only a truncated final instruction leaves a tail.
#[must_use]
pub fn decode(code: &[u8], minor: u16) -> CodeModel {
    let mut le = ash_abc_core::Reader::new(code);
    let mut insns = Vec::new();
    while le.remaining() > 0 {
        let start = le.pos();
        let saved = le.mark();
        let Ok(op) = le.read_u8() else { break };
        let defs = operands::operands_for(minor, op);
        let mut ops = Vec::new();
        let mut stop = false;
        for d in defs {
            match d.width {
                Width::U8 | Width::S8 => {
                    let Ok(b) = le.read_u8() else {
                        stop = true;
                        break;
                    };
                    ops.push(CodeOp {
                        width: d.width,
                        pool: PoolDomain::Raw,
                        value: u32::from(b),
                    });
                }
                // FFDec parity: OPT_S16 reads/writes a variable-length
                // U30 on the wire (`(short) ais.readU30()`); only the
                // executed value is 16-bit. A fixed 2-byte read desyncs
                // the walk on small pushshorts (the common case).
                Width::S16 => {
                    let Some(v) = le.read_u30().ok() else {
                        stop = true;
                        break;
                    };
                    ops.push(CodeOp {
                        width: d.width,
                        pool: PoolDomain::Raw,
                        value: v,
                    });
                }
                Width::S24 => {
                    let Some(v) = le.read_s24().ok() else {
                        stop = true;
                        break;
                    };
                    ops.push(CodeOp {
                        width: d.width,
                        pool: d.domain,
                        value: v.cast_unsigned(),
                    });
                }
                Width::U30 => {
                    let Some(v) = le.read_u30().ok() else {
                        stop = true;
                        break;
                    };
                    ops.push(CodeOp {
                        width: d.width,
                        pool: d.domain,
                        value: v,
                    });
                }
                Width::Cases => {
                    // lookupswitch: u30 count, then case_count+1 s24
                    // offsets (one per case plus the default target).
                    // The base offset was consumed as the S24 above.
                    let Some(count) = le.read_u30().ok() else {
                        stop = true;
                        break;
                    };
                    ops.push(CodeOp {
                        width: Width::U30,
                        pool: PoolDomain::Raw,
                        value: count,
                    });
                    if le.remaining() < (count as usize + 1) * 3 {
                        // Rewind: the count wasn't really a count.
                        let _ = le.seek(saved);
                        stop = true;
                        break;
                    }
                    for _ in 0..=count {
                        // Bounds verified above, so this cannot fail.
                        let v = le.read_s24().ok().unwrap_or(0);
                        ops.push(CodeOp {
                            width: Width::S24,
                            pool: PoolDomain::Raw,
                            value: v.cast_unsigned(),
                        });
                    }
                }
            }
        }
        if stop {
            let _ = le.seek(saved);
            break;
        }
        insns.push(CodeIns {
            op,
            addr: cast::to_i64(start),
            ops,
        });
    }
    CodeModel {
        insns,
        tail: code[le.pos()..].to_vec(),
    }
}

#[must_use]
pub fn insn_width(ins: &CodeIns) -> usize {
    1 + ins
        .ops
        .iter()
        .map(|o| match o.width {
            Width::U8 | Width::S8 => 1,
            // S16 is U30 on the wire (FFDec OPT_S16 parity).
            Width::S24 => 3,
            Width::U30 | Width::S16 | Width::Cases => ash_abc_core::Reader::u30_len(o.value),
        })
        .sum::<usize>()
}

/// FFDec `OffsetUpdater` semantics, applied immediately per changed address.
pub fn apply_delta(model: &mut CodeModel, exc: &mut [Exception], a: i64, delta: i64) {
    debug_assert_ne!(delta, 0);
    for ins in &mut model.insns {
        if ins.addr > a {
            ins.addr += delta;
        }
    }
    let upd = |ins_addr: i64, target: i64, off: i64| -> i64 {
        if target > a && ins_addr <= a {
            off + delta
        } else if target <= a && ins_addr > a {
            off - delta
        } else {
            off
        }
    };
    for ins in &mut model.insns {
        if is_branch(ins.op) {
            // Single S24 branch offset (operand 0). Base is the address
            // AFTER the instruction (FFDec `getTargetAddress`: address +
            // 4 + offset; all if/jump insns are 1+3 bytes). Switches use
            // the instruction address instead (see below).
            let w = cast::to_i64(insn_width(ins));
            let t = ins.addr + w + i64::from(cast::wrap_i32(ins.ops[0].value));
            ins.ops[0].value = cast::trunc_u32(upd(
                ins.addr,
                t,
                i64::from(cast::wrap_i32(ins.ops[0].value)),
            ));
        } else if ins.op == ash_abc_core::op::OP_LOOKUPSWITCH {
            // lookupswitch: operands[0] = default, [1] = count, [2..] = cases.
            let t = ins.addr + i64::from(cast::wrap_i32(ins.ops[0].value));
            ins.ops[0].value = cast::trunc_u32(upd(
                ins.addr,
                t,
                i64::from(cast::wrap_i32(ins.ops[0].value)),
            ));
            for k in 2..ins.ops.len() {
                let t = ins.addr + i64::from(cast::wrap_i32(ins.ops[k].value));
                ins.ops[k].value = cast::trunc_u32(upd(
                    ins.addr,
                    t,
                    i64::from(cast::wrap_i32(ins.ops[k].value)),
                ));
            }
        }
    }
    for e in exc.iter_mut() {
        // insAddr = -1: bounds strictly after A shift forward. Bounds are
        // Java ints (sign-extended garbage stays put, FFDec parity).
        if i64::from(cast::wrap_i32(e.from_offset)) > a {
            e.from_offset = cast::trunc_u32(i64::from(e.from_offset) + delta);
        }
        if i64::from(cast::wrap_i32(e.to_offset)) > a {
            e.to_offset = cast::trunc_u32(i64::from(e.to_offset) + delta);
        }
        if i64::from(cast::wrap_i32(e.target_offset)) > a {
            e.target_offset = cast::trunc_u32(i64::from(e.target_offset) + delta);
        }
    }
}

/// Unified per-operand remap with FFDec `setOperand` fixups.
///
/// `map` sees `(op, pool, value)` and returns `Some(new)` to rewrite,
/// `None` to keep. Width growth/shrink applies `apply_delta` once per
/// instruction (FFDec per-instruction `setOperands` parity; surviving
/// opcodes carry at most one remappable operand, so per-operand
/// immediates collapse to the same total). Returns true when any operand
/// value changed.
pub fn remap_ops(
    model: &mut CodeModel,
    exc: &mut [Exception],
    mut map: impl FnMut(u8, PoolDomain, u32) -> Option<u32>,
) -> bool {
    let mut dirty = false;
    for i in 0..model.insns.len() {
        let old_w = insn_width(&model.insns[i]);
        let op = model.insns[i].op;
        for k in 0..model.insns[i].ops.len() {
            let (pool, value) = {
                let o = &model.insns[i].ops[k];
                (o.pool, o.value)
            };
            if let Some(new) = map(op, pool, value)
                && new != value
            {
                model.insns[i].ops[k].value = new;
                dirty = true;
            }
        }
        let new_w = insn_width(&model.insns[i]);
        let delta = cast::to_i64(new_w) - cast::to_i64(old_w);
        if delta != 0 {
            let a = model.insns[i].addr;
            apply_delta(model, exc, a, delta);
        }
    }
    dirty
}

#[must_use]
pub fn encode_model(model: &CodeModel) -> Vec<u8> {
    let mut w = ash_abc_core::Writer::new();
    {
        for ins in &model.insns {
            w.write_u8(ins.op);
            for o in &ins.ops {
                match o.width {
                    Width::U8 | Width::S8 => w.write_u8(cast::trunc_u8(o.value)),
                    // S16 is U30 on the wire (FFDec OPT_S16 parity).
                    Width::U30 | Width::S16 | Width::Cases => w.write_u30(o.value),
                    Width::S24 => w.write_s24(cast::wrap_i32(o.value)),
                }
            }
        }
    }
    let mut out = w.into_inner();
    out.extend_from_slice(&model.tail);
    out
}
