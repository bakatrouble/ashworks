//! [`Instr`] encoder: symbolic instructions → AVM2 bytes against
//! an [`ash_abc_core::constant_pool::ConstantPool`].
//!
//! Pool interning mirrors `PoolBuilder` (`emitter/pools.rs`):
//! 1-based indices with a reserved dummy at 0, dedup by exact
//! value (first index wins), append-on-miss. Encoding into a
//! clone of the pool the direct byte path used therefore
//! reproduces its indices (and bytes) for the same leaf.
//!
//! Branch patching mirrors `Asm::finish`
//! (`emitter/frame/mod.rs`): displacements are s24 relative to
//! the end of the branch instruction, range-checked to
//! `[-(1<<23), 1<<23)`. [`Instr::Label`] emits no bytes (unlike
//! the emitter's loop-body `label` op, which is a codegen-level
//! choice, not an encoding rule).

use super::{Instr, LabelId, Result};
use crate::emitter::EmitError;
use ash_abc_core::constant_pool::ConstantPool;
use ash_abc_core::op::{
    OP_GETLOCAL, OP_GETLOCAL0, OP_GETLOCAL1, OP_GETLOCAL2, OP_GETLOCAL3, OP_JUMP, OP_PUSHBYTE,
    OP_PUSHDECIMAL, OP_PUSHDOUBLE, OP_PUSHFALSE, OP_PUSHINT, OP_PUSHNAN, OP_PUSHNULL, OP_PUSHSHORT,
    OP_PUSHSTRING, OP_PUSHTRUE, OP_PUSHUINT, OP_PUSHUNDEFINED,
};
use ash_abc_core::reader::Writer;
use std::collections::HashMap;

struct Patch {
    /// Offset of the 3-byte s24 field.
    pos: usize,
    /// Offset the displacement is measured from (end of `jump`).
    base: usize,
    label: LabelId,
}

/// Encode `instrs` into AVM2 instruction bytes, interning literal
/// operands into `pool` (appending new entries in first-use
/// order). On error `pool` may hold entries interned so far;
/// callers dual-running against a cloned pool discard it.
pub fn encode(instrs: &[Instr], pool: &mut ConstantPool) -> Result<Vec<u8>> {
    let mut w = Writer::new();
    let mut labels: HashMap<LabelId, usize> = HashMap::new();
    let mut patches: Vec<Patch> = Vec::new();
    for instr in instrs {
        match instr {
            Instr::PushUndefined => w.write_u8(OP_PUSHUNDEFINED),
            Instr::PushNull => w.write_u8(OP_PUSHNULL),
            Instr::PushBool(true) => w.write_u8(OP_PUSHTRUE),
            Instr::PushBool(false) => w.write_u8(OP_PUSHFALSE),
            Instr::PushNan => w.write_u8(OP_PUSHNAN),
            Instr::PushInt(v) => encode_int_value(&mut w, pool, *v),
            Instr::PushUint(v) => {
                let i = intern_uint(pool, *v);
                w.write_u8(OP_PUSHUINT);
                w.write_u30(i);
            }
            Instr::PushDouble(bits) => {
                let i = intern_double(pool, *bits);
                w.write_u8(OP_PUSHDOUBLE);
                w.write_u30(i);
            }
            Instr::PushDecimal(rep) => {
                let i = intern_decimal(pool, *rep);
                w.write_u8(OP_PUSHDECIMAL);
                w.write_u30(i);
            }
            Instr::PushString(s) => {
                let i = intern_string(pool, s.as_bytes());
                w.write_u8(OP_PUSHSTRING);
                w.write_u30(i);
            }
            Instr::GetLocal(r) => encode_getlocal(&mut w, *r),
            Instr::Label(id) => {
                if labels.insert(*id, w.len()).is_some() {
                    return Err(EmitError::DuplicateInstrLabel { label: id.0 });
                }
            }
            Instr::Jump(id) => {
                w.write_u8(OP_JUMP);
                let pos = w.len();
                w.write_s24(0);
                patches.push(Patch {
                    pos,
                    base: pos + 3,
                    label: *id,
                });
            }
        }
    }
    for p in &patches {
        let target = labels.get(&p.label).ok_or(EmitError::UnboundLabel {
            label: p.label.0 as usize,
        })?;
        let off = *target as isize - p.base as isize;
        if !(-(1 << 23)..(1 << 23)).contains(&off) {
            return Err(EmitError::BranchOffsetOutOfRange);
        }
        w.write_s24_at(p.pos, off as i32);
    }
    Ok(w.into_inner())
}

/// Encode against a fresh pool (dummy entry 0 in each section,
/// mirroring `PoolBuilder::new`); returns the bytes and the pool
/// so callers can inspect or transplant the interned entries.
pub fn encode_fragment(instrs: &[Instr]) -> Result<(Vec<u8>, ConstantPool)> {
    let mut pool = fresh_pool();
    let bytes = encode(instrs, &mut pool)?;
    Ok((bytes, pool))
}

fn fresh_pool() -> ConstantPool {
    ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![Vec::new()],
        namespaces: vec![(0, 0)],
        ns_sets: vec![Vec::new()],
        multinames: vec![ash_abc_core::constant_pool::Multiname::QName { ns: 0, name: 0 }],
    }
}

/// Int ladder transcribed from `gen_int_value`
/// (`emitter/expressions/literals.rs`): signed-byte range inline,
/// short range as wrapped full-`u32` LEB128, wider pooled.
fn encode_int_value(w: &mut Writer, pool: &mut ConstantPool, v: i32) {
    if (-128..128).contains(&v) {
        w.write_u8(OP_PUSHBYTE);
        w.write_u8(v as u8);
    } else if (-32_768..32_768).contains(&v) {
        w.write_u8(OP_PUSHSHORT);
        w.write_u30(v as u32);
    } else {
        let i = intern_int(pool, v);
        w.write_u8(OP_PUSHINT);
        w.write_u30(i);
    }
}

/// Register-load shorthands transcribed from `Frame::getlocal`
/// (`emitter/frame/impl_frame.rs`).
fn encode_getlocal(w: &mut Writer, r: u32) {
    match r {
        0 => w.write_u8(OP_GETLOCAL0),
        1 => w.write_u8(OP_GETLOCAL1),
        2 => w.write_u8(OP_GETLOCAL2),
        3 => w.write_u8(OP_GETLOCAL3),
        _ => {
            w.write_u8(OP_GETLOCAL);
            w.write_u30(r);
        }
    }
}

fn intern_int(pool: &mut ConstantPool, v: i32) -> u32 {
    for (i, &x) in pool.ints.iter().enumerate().skip(1) {
        if x == v {
            return i as u32;
        }
    }
    let i = pool.ints.len() as u32;
    pool.ints.push(v);
    i
}

fn intern_uint(pool: &mut ConstantPool, v: u32) -> u32 {
    for (i, &x) in pool.uints.iter().enumerate().skip(1) {
        if x == v {
            return i as u32;
        }
    }
    let i = pool.uints.len() as u32;
    pool.uints.push(v);
    i
}

fn intern_double(pool: &mut ConstantPool, bits: u64) -> u32 {
    for (i, &x) in pool.doubles.iter().enumerate().skip(1) {
        if x == bits {
            return i as u32;
        }
    }
    let i = pool.doubles.len() as u32;
    pool.doubles.push(bits);
    i
}

fn intern_decimal(pool: &mut ConstantPool, rep: [u8; 16]) -> u32 {
    let decimals = pool.decimals.get_or_insert_with(|| vec![[0u8; 16]]);
    for (i, x) in decimals.iter().enumerate().skip(1) {
        if *x == rep {
            return i as u32;
        }
    }
    let i = decimals.len() as u32;
    decimals.push(rep);
    i
}

fn intern_string(pool: &mut ConstantPool, b: &[u8]) -> u32 {
    for (i, x) in pool.strings.iter().enumerate().skip(1) {
        if x.as_slice() == b {
            return i as u32;
        }
    }
    let i = pool.strings.len() as u32;
    pool.strings.push(b.to_vec());
    i
}
