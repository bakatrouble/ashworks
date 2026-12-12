//! Branch-fixing code remapper: pool/method/class operands rewritten,
//! branch and exception offsets re-based on the new layout.
//!
//! Pass 1 (`peephole::run`) decides the emitted instructions and records
//! the byte position of every jump target; this module is pass 2, which
//! writes the operands.

use std::collections::HashMap;

use crate::reader::Writer;

use super::MergeError;
use super::intern::Merger;
use super::lookup::lookup_pool;
use super::operands::{Operand, operand_shape, u30_len_of, write_s24};
use super::parse::{CpKind, Instr, OperandValue, parse_code};
use super::peephole;

/// Resolve one instruction's remappable operands to merged indices
/// (pool interning already ran in the visit pass; look the merged
/// indices back up without inserting).
fn resolve_operands(
    merger: &Merger<'_>,
    file: usize,
    method_base: u32,
    class_base: u32,
    instr: &Instr,
) -> Result<Vec<(OperandValue, u32)>, MergeError> {
    let mut ops = Vec::with_capacity(instr.operands.len());
    for op in &instr.operands {
        match *op {
            OperandValue::PoolIndex(v, kind) => {
                let new = lookup_pool(
                    &merger.pool,
                    &merger.files[file].pool,
                    v,
                    kind,
                    merger.debug,
                )?;
                ops.push((*op, new));
            }
            OperandValue::Method(v) => ops.push((*op, method_base + v)),
            OperandValue::Class(v) => ops.push((*op, class_base + v)),
            OperandValue::BranchTarget(_) => ops.push((*op, 0)),
        }
    }
    Ok(ops)
}

/// Remap one body's code: pool/method/class operands rewritten, branch
/// and exception offsets re-based on the new layout.
pub(crate) fn remap_code(
    merger: &mut Merger<'_>,
    file: usize,
    code: &[u8],
    method_base: u32,
    class_base: u32,
    exceptions: &[super::model::Exc],
) -> Result<(Vec<u8>, Vec<super::model::Exc>), MergeError> {
    let debug = merger.debug;
    let instrs = parse_code(code, debug)?;
    let mut resolved = Vec::with_capacity(instrs.len());
    for instr in &instrs {
        resolved.push(resolve_operands(
            merger,
            file,
            method_base,
            class_base,
            instr,
        )?);
    }
    // Pass 1: peephole rewrites and target positions.
    let exception_points: Vec<usize> = exceptions
        .iter()
        .flat_map(|ex| [ex.start as usize, ex.end as usize, ex.target as usize])
        .collect();
    let peep = peephole::run(&instrs, &resolved, &exception_points, merger.peephole)?;
    // Pass 2: operands, with branch offsets from the recorded positions.
    let mut out = Vec::with_capacity(peep.len);
    for op in &peep.ops {
        let start = out.len();
        out.push(op.opcode);
        emit_operands(
            &mut out,
            op.opcode,
            &op.resolved,
            &op.raw,
            &op.orig_s24,
            &peep.maps,
            start,
        )?;
        debug_assert_eq!(out.len() - start, op.size);
    }
    debug_assert_eq!(out.len(), peep.len);
    // Exceptions: absolute code offsets → new layout (`getOffset`,
    // unmapped → 0).
    let at = |old: u32| peep.maps.get(&(old as usize)).copied().unwrap_or(0) as u32;
    let mut new_exceptions = Vec::with_capacity(exceptions.len());
    for ex in exceptions {
        let type_name = lookup_pool(
            &merger.pool,
            &merger.files[file].pool,
            ex.type_name,
            CpKind::Mn,
            debug,
        )?;
        let name = if ex.name != 0 {
            lookup_pool(
                &merger.pool,
                &merger.files[file].pool,
                ex.name,
                CpKind::Mn,
                debug,
            )?
        } else {
            0
        };
        new_exceptions.push(super::model::Exc {
            start: at(ex.start),
            end: at(ex.end),
            target: at(ex.target),
            type_name,
            name,
        });
    }
    Ok((out, new_exceptions))
}

/// Byte length of already-resolved operands (`s24`s are fixed 3
/// bytes; `u30`s are re-encoded minimally).
pub(super) fn operand_len(resolved: &[(OperandValue, u32)], raw: &[u8]) -> usize {
    let mut len = raw.len();
    for (op, value) in resolved {
        match op {
            OperandValue::PoolIndex(..) | OperandValue::Method(..) | OperandValue::Class(..) => {
                len += u30_len_of(*value);
            }
            OperandValue::BranchTarget(_) => {
                len += 3;
            }
        }
    }
    len
}

fn branch_target(resolved: &[(OperandValue, u32)]) -> Result<usize, MergeError> {
    let Some((OperandValue::BranchTarget(t), _)) = resolved.first() else {
        return Err(MergeError::BadIndex("branch without target".to_string()));
    };
    Ok(*t)
}

/// Emit a rebased `Branch` operand (relative to the instruction end).
fn emit_branch(
    out: &mut Vec<u8>,
    resolved: &[(OperandValue, u32)],
    orig_s24: &[i32],
    old_to_new: &HashMap<usize, usize>,
    new_start: usize,
) -> Result<(), MergeError> {
    let target = branch_target(resolved)?;
    if let Some(&new_target) = old_to_new.get(&target) {
        let new_end = new_start + 1 + 3;
        write_s24(out, new_target as i32 - new_end as i32);
    } else {
        // Unreachable-code jump the reference cannot rebase
        // either (pass 2 `updateOffset` no-op): keep pass-1
        // (original) bytes.
        let orig = orig_s24.first().copied().unwrap_or(0);
        write_s24(out, orig);
    }
    Ok(())
}

/// Emit a rebased `Switch` operand (`raw` holds the case-count field;
/// targets are relative to the opcode).
fn emit_switch(
    out: &mut Vec<u8>,
    resolved: &[(OperandValue, u32)],
    raw: &[u8],
    orig_s24: &[i32],
    old_to_new: &HashMap<usize, usize>,
    new_start: usize,
) -> Result<(), MergeError> {
    let mut encoded = Vec::with_capacity(resolved.len());
    for (k, (op, _)) in resolved.iter().enumerate() {
        let OperandValue::BranchTarget(t) = op else {
            return Err(MergeError::BadIndex("switch without target".to_string()));
        };
        let orig = orig_s24.get(k).copied().unwrap_or(0);
        encoded.push(match old_to_new.get(t) {
            Some(&new_target) => new_target as i32 - new_start as i32,
            None => orig,
        });
    }
    // ABC layout: default s24, case count (u30), then count + 1 case s24s.
    let (default, cases) = encoded
        .split_first()
        .ok_or_else(|| MergeError::BadIndex("switch without default".to_string()))?;
    write_s24(out, *default);
    out.extend_from_slice(raw);
    for off in cases {
        write_s24(out, *off);
    }
    Ok(())
}

fn emit_index_operand(
    out: &mut Vec<u8>,
    resolved: &[(OperandValue, u32)],
) -> Result<(), MergeError> {
    let Some((_, value)) = resolved.first() else {
        return Err(MergeError::BadIndex("missing operand".to_string()));
    };
    let mut w = Writer::new();
    w.write_u30(*value);
    out.extend_from_slice(&w.into_inner());
    Ok(())
}

fn emit_operands(
    out: &mut Vec<u8>,
    opcode: u8,
    resolved: &[(OperandValue, u32)],
    raw: &[u8],
    orig_s24: &[i32],
    old_to_new: &HashMap<usize, usize>,
    new_start: usize,
) -> Result<(), MergeError> {
    let shape = operand_shape(opcode)?;
    match shape {
        Operand::None
        | Operand::Byte
        | Operand::U30
        | Operand::U30Pair
        | Operand::ExIndex
        | Operand::DebugLine => {
            out.extend_from_slice(raw);
        }
        Operand::Branch => {
            emit_branch(out, resolved, orig_s24, old_to_new, new_start)?;
        }
        Operand::Switch => {
            emit_switch(out, resolved, raw, orig_s24, old_to_new, new_start)?;
        }
        Operand::Str
        | Operand::DebugFile
        | Operand::Ns
        | Operand::Int
        | Operand::Uint
        | Operand::Double
        | Operand::Decimal
        | Operand::Mn
        | Operand::Method
        | Operand::Class => {
            emit_index_operand(out, resolved)?;
        }
        Operand::MnArgc | Operand::MethodArgc => {
            emit_index_operand(out, resolved)?;
            out.extend_from_slice(raw);
        }
        Operand::Debug => {
            // `raw` holds the two u8s + trailing linenum; the string
            // index is resolved[0].
            if raw.len() < 2 {
                return Err(MergeError::BadIndex("debug op raw too short".to_string()));
            }
            out.push(raw[0]);
            emit_index_operand(out, resolved)?;
            out.push(raw[1]);
            out.extend_from_slice(&raw[2..]);
        }
    }
    Ok(())
}
