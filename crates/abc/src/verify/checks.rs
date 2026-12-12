//! Operand and range checks: pool/table indices, register bounds, branch
//! and exception boundaries, `lookupswitch` case ordering.

#![allow(
    clippy::cast_possible_truncation,
    reason = "pool/table indices are u30 fields compared against in-memory lengths"
)]

use std::collections::{HashMap, HashSet, VecDeque};

use super::decode::Instr;
use super::tables::{spec, Flow, IndexKind, PoolKind};
use super::{MethodBody, VerifyError};
use crate::constant_pool::{ConstantPool, Multiname};

fn pool_len(pool: &ConstantPool, kind: PoolKind) -> usize {
    match kind {
        PoolKind::Int => pool.ints.len(),
        PoolKind::Uint => pool.uints.len(),
        PoolKind::Double => pool.doubles.len(),
        PoolKind::Decimal => pool.decimals.as_ref().map_or(0, Vec::len),
        PoolKind::Str => pool.strings.len(),
        PoolKind::Namespace => pool.namespaces.len(),
        PoolKind::Multiname => pool.multinames.len(),
    }
}

fn check_pool(
    pool: &ConstantPool,
    pc: usize,
    op: u8,
    kind: PoolKind,
    index: u32,
) -> Result<(), VerifyError> {
    let len = pool_len(pool, kind);
    // Index 0 is the absent/wildcard slot: always valid for multinames,
    // never a real entry in the numeric/string/namespace pools.
    let ok = if kind == PoolKind::Multiname {
        index == 0 || (index as usize) < len
    } else {
        index != 0 && (index as usize) < len
    };
    if ok {
        Ok(())
    } else {
        Err(VerifyError::PoolIndexOutOfBounds {
            pc,
            opcode: op,
            kind: kind.label(),
            index,
            pool_len: len as u32,
        })
    }
}

/// Runtime-name multiname kinds (everything else — `QName`, `QNameA`,
/// `Multiname`, `MultinameA`, `TypeName` — is a compile-time type form).
fn mn_kind_label(mn: &Multiname) -> Option<&'static str> {
    match mn {
        Multiname::RTQName { .. } => Some("RTQName"),
        Multiname::RTQNameA { .. } => Some("RTQNameA"),
        Multiname::RTQNameL => Some("RTQNameL"),
        Multiname::RTQNameLA => Some("RTQNameLA"),
        Multiname::MultinameL { .. } => Some("MultinameL"),
        Multiname::MultinameLA { .. } => Some("MultinameLA"),
        Multiname::QName { .. }
        | Multiname::QNameA { .. }
        | Multiname::Multiname { .. }
        | Multiname::MultinameA { .. }
        | Multiname::TypeName { .. } => None,
    }
}

fn check_local(pc: usize, op: u8, index: u32, max_registers: u32) -> Result<(), VerifyError> {
    if index < max_registers {
        Ok(())
    } else {
        Err(VerifyError::LocalIndexOutOfBounds {
            pc,
            opcode: op,
            index,
            max_registers,
        })
    }
}

/// Per-instruction operand checks (all instructions, reachable or not):
/// pool indices, method/class indices, register bounds.
pub(crate) fn check_operands(
    pool: &ConstantPool,
    body: &MethodBody,
    instrs: &[Instr],
    method_count: u32,
    class_count: u32,
) -> Result<(), VerifyError> {
    for ins in instrs {
        let Some(sp) = spec(ins.op) else {
            continue; // unreachable: decode rejects unknown opcodes
        };
        if let Some(kind) = sp.pool {
            check_pool(pool, ins.pc, ins.op, kind, ins.a)?;
        }
        match sp.index {
            IndexKind::Method => {
                if ins.a >= method_count {
                    return Err(VerifyError::MethodIndexOutOfBounds {
                        pc: ins.pc,
                        opcode: ins.op,
                        index: ins.a,
                        count: method_count,
                    });
                }
            }
            IndexKind::Class => {
                if ins.a >= class_count {
                    return Err(VerifyError::ClassIndexOutOfBounds {
                        pc: ins.pc,
                        opcode: ins.op,
                        index: ins.a,
                        count: class_count,
                    });
                }
            }
            IndexKind::Exception => {
                let count = u32::try_from(body.exceptions.len()).unwrap_or(u32::MAX);
                if ins.a >= count {
                    return Err(VerifyError::ExceptionIndexOutOfBounds {
                        pc: ins.pc,
                        index: ins.a,
                        count,
                    });
                }
            }
            IndexKind::None => {}
        }
        // Operand-domain checks beyond the numeric pool bound:
        // scope-search ops need a real (nonzero) multiname, and
        // type-operand ops (`coerce`/`astype`/`istype`) need a
        // compile-time type multiname, not a runtime-name form.
        if matches!(ins.op, 0x5d..=0x60) && ins.a == 0 {
            return Err(VerifyError::PoolIndexOutOfBounds {
                pc: ins.pc,
                opcode: ins.op,
                kind: PoolKind::Multiname.label(),
                index: 0,
                pool_len: pool_len(pool, PoolKind::Multiname) as u32,
            });
        }
        if matches!(ins.op, 0x80 | 0x86 | 0xb2) {
            if let Some(mn) = pool.multinames.get(ins.a as usize) {
                if let Some(kind) = mn_kind_label(mn) {
                    return Err(VerifyError::MultinameKindMismatch {
                        pc: ins.pc,
                        opcode: ins.op,
                        index: ins.a,
                        kind,
                    });
                }
            }
        }
        if sp.local_a {
            check_local(ins.pc, ins.op, ins.a, body.max_registers)?;
        }
        if sp.local_b {
            check_local(ins.pc, ins.op, ins.b, body.max_registers)?;
        }
        // Implicit registers of the `getlocal0..3` / `setlocal0..3` forms.
        if (0xd0..=0xd7).contains(&ins.op) {
            check_local(ins.pc, ins.op, u32::from(ins.op & 0x03), body.max_registers)?;
        }
        // `debug` (type 0 = local): name string + register slot.
        if ins.op == 0xef {
            if ins.debug_type <= 1 {
                check_pool(pool, ins.pc, ins.op, PoolKind::Str, ins.a)?;
            }
            if ins.debug_type == 0 {
                check_local(
                    ins.pc,
                    ins.op,
                    u32::from(ins.debug_slot),
                    body.max_registers,
                )?;
            }
        }
    }
    Ok(())
}

pub(crate) fn successors(ins: &Instr, idx: usize, by_pc: &HashMap<usize, usize>) -> Vec<usize> {
    let fall = spec(ins.op).map_or(Flow::Fall, |s| s.flow);
    let mut out = Vec::new();
    let branch = |t: i64, out: &mut Vec<usize>| {
        if let Ok(u) = usize::try_from(t) {
            if let Some(&j) = by_pc.get(&u) {
                out.push(j);
            }
        }
    };
    match fall {
        Flow::Jump => {
            if let Some(t) = ins.target {
                branch(t, &mut out);
            }
        }
        Flow::Cond => {
            out.push(idx + 1);
            if let Some(t) = ins.target {
                branch(t, &mut out);
            }
        }
        Flow::Switch => {
            if let Some(sw) = &ins.switch {
                branch(sw.default, &mut out);
                for &t in &sw.cases {
                    branch(t, &mut out);
                }
            }
        }
        Flow::Fall => out.push(idx + 1),
        Flow::Return | Flow::Throw => {}
    }
    out
}

/// CFG reachability from the entry instruction and exception targets.
pub(crate) fn reachable(
    instrs: &[Instr],
    body: &MethodBody,
    by_pc: &HashMap<usize, usize>,
) -> Vec<bool> {
    let mut seen = vec![false; instrs.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mark = |i: usize, flags: &mut Vec<bool>, frontier: &mut VecDeque<usize>| {
        if !flags[i] {
            flags[i] = true;
            frontier.push_back(i);
        }
    };
    if !instrs.is_empty() {
        mark(0, &mut seen, &mut queue);
    }
    for e in &body.exceptions {
        if let Some(&i) = by_pc.get(&(e.target as usize)) {
            mark(i, &mut seen, &mut queue);
        }
    }
    while let Some(i) = queue.pop_front() {
        for j in successors(&instrs[i], i, by_pc) {
            if j < instrs.len() && !seen[j] {
                seen[j] = true;
                queue.push_back(j);
            }
        }
    }
    seen
}

fn on_boundary(target: i64, boundaries: &HashSet<usize>) -> bool {
    matches!(usize::try_from(target), Ok(u) if boundaries.contains(&u))
}

/// Branch/`lookupswitch` targets of *reachable* instructions must land
/// on instruction boundaries (inside the code; the code end is not a
/// valid branch target). Unreachable instructions are exempt: the
/// reference codegen leaves relocated dead jumps (including past the
/// code end) after terminal returns, and the reference verifier
/// tolerates them. `lookupswitch` case displacements must be
/// non-decreasing (stacked cases legitimately share one target).
pub(crate) fn check_branches(
    instrs: &[Instr],
    boundaries: &HashSet<usize>,
    reachable: &[bool],
) -> Result<(), VerifyError> {
    for (idx, ins) in instrs.iter().enumerate() {
        if !reachable[idx] {
            continue;
        }
        if let Some(t) = ins.target {
            if !on_boundary(t, boundaries) {
                return Err(VerifyError::BranchTargetMisaligned {
                    pc: ins.pc,
                    target: t,
                });
            }
        }
        if let Some(sw) = &ins.switch {
            if !on_boundary(sw.default, boundaries) {
                return Err(VerifyError::BranchTargetMisaligned {
                    pc: ins.pc,
                    target: sw.default,
                });
            }
            for &t in &sw.cases {
                if !on_boundary(t, boundaries) {
                    return Err(VerifyError::BranchTargetMisaligned {
                        pc: ins.pc,
                        target: t,
                    });
                }
            }
            for w in sw.raw_cases.windows(2) {
                if w[1] < w[0] {
                    return Err(VerifyError::LookupSwitchUnsorted { pc: ins.pc });
                }
            }
        }
    }
    Ok(())
}

fn in_range_or_end(pos: u32, code_len: usize, boundaries: &HashSet<usize>) -> bool {
    let p = pos as usize;
    p == code_len || boundaries.contains(&p)
}

/// Exception-table checks: `from < to <= len`, `from`/`to`/`target` on
/// boundaries or at the code end, type/name pool indices in bounds
/// (0 = catch-all / unnamed is allowed).
pub(crate) fn check_exceptions(
    pool: &ConstantPool,
    body: &MethodBody,
    boundaries: &HashSet<usize>,
) -> Result<(), VerifyError> {
    let code_len = body.code.len();
    for (i, e) in body.exceptions.iter().enumerate() {
        if e.from >= e.to {
            return Err(VerifyError::ExceptionRangeInvalid {
                index: i,
                reason: "from >= to",
            });
        }
        if (e.to as usize) > code_len {
            return Err(VerifyError::ExceptionRangeInvalid {
                index: i,
                reason: "to past code end",
            });
        }
        for (what, pos) in [("from", e.from), ("to", e.to), ("target", e.target)] {
            if !in_range_or_end(pos, code_len, boundaries) {
                return Err(VerifyError::ExceptionMisaligned {
                    index: i,
                    field: what,
                    offset: pos,
                });
            }
        }
        if e.type_name != 0 {
            check_pool(pool, 0, 0, PoolKind::Multiname, e.type_name).map_err(|_| {
                VerifyError::ExceptionRangeInvalid {
                    index: i,
                    reason: "type multiname out of bounds",
                }
            })?;
        }
        if e.name != 0 {
            // The variable-name field is a multiname index (0 = unnamed).
            check_pool(pool, 0, 0, PoolKind::Multiname, e.name).map_err(|_| {
                VerifyError::ExceptionRangeInvalid {
                    index: i,
                    reason: "variable name multiname out of bounds",
                }
            })?;
        }
    }
    Ok(())
}
