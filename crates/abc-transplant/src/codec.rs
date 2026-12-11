// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared ABC bytecode codec: decode to an address-tracked model,
//! FFDec-exact branch/exception fixups, canonical re-encode.
//!
//! Used by both the delete compactor (per-operand `setOperand` parity) and
//! the merge engine (per-instruction `setOperands` parity).
use crate::cast;
use crate::opcodes::{self, Pool, Width};
use bitter::{BitReader as _, LittleEndianReader};
use swf::avm2::types::Exception;

/// u30 as canonical LEB128, bytes emitted through bitter.
pub fn enc_u30(w: &mut crate::bits::BitWriter<&mut Vec<u8>>, mut v: u32) {
    loop {
        let mut b = cast::trunc_u8(v & 0x7f);
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        emit(w, b);
        if v == 0 {
            break;
        }
    }
}

/// S24 as low 24 bits (FFDec writeS24: no range check), little-endian
/// byte order (see read_s24_at).
pub fn enc_s24(w: &mut crate::bits::BitWriter<&mut Vec<u8>>, v: i32) {
    let u = cast::bits_u32(v) & 0xff_ffff;
    emit(w, cast::trunc_u8(u & 0xff));
    emit(w, cast::trunc_u8((u >> 8) & 0xff));
    emit(w, cast::trunc_u8((u >> 16) & 0xff));
}

/// One byte through bitter. Vec-backed writes cannot fail; the io::Result
/// exists for general writers and is intentionally ignored here.
fn emit(w: &mut crate::bits::BitWriter<&mut Vec<u8>>, b: u8) {
    let _ = w.write_u8(b);
}

#[must_use]
pub fn width_of_u30(v: u32) -> usize {
    let mut n = 1;
    let mut x = v;
    while x >= 0x80 {
        x >>= 7;
        n += 1;
    }
    n
}

/// A decoded instruction: opcode, current address, operands.
pub struct CodeIns {
    pub op: u8,
    pub addr: i64,
    pub ops: Vec<CodeOp>,
}

pub struct CodeOp {
    pub width: Width,
    pub pool: Pool,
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

fn is_branch(op: u8) -> bool {
    // Exactly FFDec's IfTypeIns implementors (JumpIns implements IfTypeIns).
    (abc::op::OP_IFNLT..=abc::op::OP_IFSTRICTNE).contains(&op)
}

/// U30 LEB128 operand from a little-endian cursor. `None` on truncation
/// (the walker stops, FFDec parity). LEB128 groups are byte-ordered,
/// so whole-byte reads preserve the encoding exactly.
pub(crate) fn read_u30(le: &mut LittleEndianReader) -> Option<u32> {
    let mut v = 0u32;
    for i in 0..5 {
        let b = le.read_u8()?;
        v |= u32::from(b & 0x7f) << (7 * i);
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// Decode the full instruction stream on a little-endian cursor;
/// only a truncated final instruction leaves a tail.
#[must_use]
pub fn decode(code: &[u8], minor: u16) -> CodeModel {
    let mut le = LittleEndianReader::new(code);
    let mut insns = Vec::new();
    while le.bytes_remaining() > 0 {
        let start = code.len() - le.bytes_remaining();
        let saved = le;
        let Some(op) = le.read_u8() else { break };
        let defs = opcodes::operands_for(minor, op);
        let mut ops = Vec::new();
        let mut stop = false;
        for d in defs {
            match d.width {
                Width::U8 | Width::S8 => {
                    let Some(b) = le.read_u8() else {
                        stop = true;
                        break;
                    };
                    ops.push(CodeOp {
                        width: d.width,
                        pool: Pool::Raw,
                        value: u32::from(b),
                    });
                }
                // FFDec parity: OPT_S16 reads/writes a variable-length
                // U30 on the wire (`(short) ais.readU30()`); only the
                // executed value is 16-bit. A fixed 2-byte read desyncs
                // the walk on small pushshorts (the common case).
                Width::S16 => {
                    let Some(v) = read_u30(&mut le) else {
                        stop = true;
                        break;
                    };
                    ops.push(CodeOp {
                        width: d.width,
                        pool: Pool::Raw,
                        value: v,
                    });
                }
                Width::S24 => {
                    let Some(v) = le.read_signed_bits(24) else {
                        stop = true;
                        break;
                    };
                    ops.push(CodeOp {
                        width: d.width,
                        pool: d.domain,
                        value: cast::trunc_u32(v),
                    });
                }
                Width::U30 => {
                    let Some(v) = read_u30(&mut le) else {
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
                    let Some(count) = read_u30(&mut le) else {
                        stop = true;
                        break;
                    };
                    ops.push(CodeOp {
                        width: Width::U30,
                        pool: Pool::Raw,
                        value: count,
                    });
                    if le.bytes_remaining() < (count as usize + 1) * 3 {
                        // Rewind: the count wasn't really a count.
                        le = saved;
                        stop = true;
                        break;
                    }
                    for _ in 0..=count {
                        // Bounds verified above, so this cannot fail.
                        let v = le.read_signed_bits(24).unwrap_or(0);
                        ops.push(CodeOp {
                            width: Width::S24,
                            pool: Pool::Raw,
                            value: cast::trunc_u32(v),
                        });
                    }
                }
            }
        }
        if stop {
            le = saved;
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
        tail: code[code.len() - le.bytes_remaining()..].to_vec(),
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
            Width::U30 | Width::S16 | Width::Cases => width_of_u30(o.value),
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
        } else if ins.op == abc::op::OP_LOOKUPSWITCH {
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
    mut map: impl FnMut(u8, Pool, u32) -> Option<u32>,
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
            if let Some(new) = map(op, pool, value) {
                if new != value {
                    model.insns[i].ops[k].value = new;
                    dirty = true;
                }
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
    let mut out = Vec::new();
    {
        let mut w = crate::bits::BitWriter::new(&mut out);
        for ins in &model.insns {
            emit(&mut w, ins.op);
            for o in &ins.ops {
                match o.width {
                    Width::U8 | Width::S8 => emit(&mut w, cast::trunc_u8(o.value)),
                    // S16 is U30 on the wire (FFDec OPT_S16 parity).
                    Width::U30 | Width::S16 | Width::Cases => enc_u30(&mut w, o.value),
                    Width::S24 => enc_s24(&mut w, cast::wrap_i32(o.value)),
                }
            }
        }
    }
    out.extend_from_slice(&model.tail);
    out
}
