//! Stack- and scope-depth dataflow over the decoded instruction graph.
//!
//! Entry depths are 0 (operand) and the body's `scope_depth` at the
//! first instruction. Exception targets are seeded with operand
//! depth 1 (the caught exception object) at the initial scope depth.
//! Depths min-merge at joins, never underflow an instruction's pops
//! (operand or scope), and never exceed the declared `max_stack` /
//! `max_scope` (plus the asc header slack). Unreachable instructions
//! are skipped here (operand checks still apply to them).
//!
//! Return-kind rule (checked on reachable returns): a method with a
//! declared non-void return type must use `returnvalue`; a `:void`
//! method may use either (a returned value is coerced away — the
//! reference codegen emits such bodies); an undeclared return type
//! (index 0) may use either.

#![allow(
    clippy::cast_possible_truncation,
    reason = "argc operands are u30 fields; depths are bounded by max_stack checks"
)]

use std::collections::{HashMap, VecDeque};

use super::checks::successors;
use super::decode::Instr;
use super::{MethodBody, VerifyError};
use crate::constant_pool::{ConstantPool, Multiname};

/// Declared return shape of the owning method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReturnKind {
    /// Declared `:void`.
    Void,
    /// Declared non-void return type.
    Declared,
    /// No annotation (return-type index 0).
    Undeclared,
}

/// Runtime-name (`late`) multinames push the property name at run time,
/// so property ops pop one extra operand (the reference verifier's
/// rule; e.g. `getproperty` is 2→1 for `RTQName` operands, 1→1 for
/// static `QName`/`Multiname` operands).
fn late_extra(pool: &ConstantPool, ins_op: u8, index: u32) -> u32 {
    let late_op = matches!(
        ins_op,
        0x04 | 0x05
            | 0x45
            | 0x46
            | 0x4a
            | 0x4c
            | 0x4e
            | 0x4f
            | 0x59
            | 0x5d
            | 0x5e
            | 0x5f
            | 0x60
            | 0x61
            | 0x66
            | 0x68
            | 0x6a
    );
    if !late_op {
        return 0;
    }
    let late = matches!(
        pool.multinames.get(index as usize),
        Some(
            Multiname::RTQName { .. }
                | Multiname::RTQNameA { .. }
                | Multiname::RTQNameL
                | Multiname::RTQNameLA
                | Multiname::MultinameL { .. }
                | Multiname::MultinameLA { .. }
        )
    );
    u32::from(late)
}

/// `(pops, pushes)` for one instruction. Shared with
/// `crate::optimizer::ir` frame analysis (same opcode, first/second
/// `u30` operands; the optimizer IR passes its decoded operands).
pub(crate) fn effect(pool: &ConstantPool, op: u8, a: u32, b: u32) -> (u32, u32) {
    let (pops, pushes) = match op {
        // Push-one forms.
        0x20
        | 0x21
        | 0x22
        | 0x24
        | 0x25
        | 0x26
        | 0x27
        | 0x28
        | 0x2c
        | 0x2d
        | 0x2e
        | 0x2f
        | 0x31
        | 0x33
        | 0x34
        | 0x40
        | 0x57
        | 0x5d
        | 0x5e
        | 0x5f
        | 0x60
        | 0x62
        | 0x64
        | 0x65
        | 0x67
        | 0x6e
        | 0x32
        | 0xd0..=0xd3 => (0, 1), // incl. hasnext2 boolean
        // Pop-one forms (incl. deldescendants, iftrue/iffalse, lookupswitch).
        0x03
        | 0x06
        | 0x07
        | 0x11
        | 0x12
        | 0x1b
        | 0x1c
        | 0x29
        | 0x30
        | 0x48
        | 0x5b
        | 0x63
        | 0x6f
        | 0xd4..=0xd7 => (1, 0),
        // Pop-two, push-none forms.
        0x05 | 0x0c..=0x0f | 0x13..=0x1a | 0x3a..=0x3e | 0x61 | 0x68 | 0x6d => (2, 0),
        // One-in, one-out forms (incl. convert_*/coerce_*, li*/sxi*, newclass).
        0x04
        | 0x35..=0x39
        | 0x50..=0x52
        | 0x58
        | 0x59
        | 0x66
        | 0x6a
        | 0x6c
        | 0x70..=0x7a
        | 0x80..=0x85
        | 0x86
        | 0x88
        | 0x89
        | 0x8f
        | 0x90
        | 0x91
        | 0x93
        | 0x95..=0x97
        | 0x9c
        | 0x9e
        | 0xb2
        | 0xc0
        | 0xc1
        | 0xc4 => (1, 1),
        // `newcatch`: exception in, exception + catch scope out.
        0x2a | 0x5a => (1, 2),
        // Two-in, one-out forms (incl. astypelate/istypelate, *_p binary).
        0x1e | 0x1f | 0x23 | 0x87 | 0xa0..=0xb1 | 0xb3..=0xb9 | 0xc5..=0xc7 => (2, 1),
        0x2b => (2, 2),                   // swap
        0x55 => (a.saturating_mul(2), 1), // newobject pops key/value pairs
        0x56 => (a, 1),                   // newarray
        0x41 | 0x42 | 0x53 => (a.saturating_add(1), 1),
        0x43 | 0x44 | 0x45 | 0x46 | 0x4a | 0x4c => (b.saturating_add(1), 1),
        0x49 => (a.saturating_add(1), 0),
        0x4e | 0x4f => (b.saturating_add(1), 0),
        // Everything else (nop, label, debug*, kill, inclocal*, popscope,
        // returnvoid, …) leaves the operand stack untouched.
        _ => (0, 0),
    };
    (pops.saturating_add(late_extra(pool, op, a)), pushes)
}

/// Scope-stack delta: `pushscope`/`pushwith`/`newcatch` push one
/// scope (the catch scope object `dup; pushscope` in handler code
/// stores into a copy of it), `popscope` pops one.
pub(crate) fn scope_delta(op: u8) -> i32 {
    match op {
        0x30 | 0x1c | 0x5a => 1,
        0x1d => -1,
        _ => 0,
    }
}

/// One instruction step: entry-limit checks, operand/scope effects,
/// return-kind check. Returns `(out_state, peak_candidate)`.
#[allow(
    clippy::too_many_arguments,
    reason = "one helper mirrors the step's dataflow inputs"
)]
fn step(
    pool: &ConstantPool,
    ins: &Instr,
    body: &MethodBody,
    kind: ReturnKind,
    d: u32,
    s: u32,
    limit: u32,
    scope_limit: u32,
) -> Result<((u32, u32), u32), VerifyError> {
    if d > limit {
        return Err(VerifyError::StackOverflow {
            pc: ins.pc,
            opcode: ins.op,
            max_stack: body.max_stack,
        });
    }
    if s > scope_limit {
        return Err(VerifyError::ScopeOverflow {
            pc: ins.pc,
            opcode: ins.op,
            max_scope: body.max_scope,
            peak: s,
        });
    }
    let (pops, pushes) = effect(pool, ins.op, ins.a, ins.b);
    if d < pops {
        return Err(VerifyError::StackUnderflow {
            pc: ins.pc,
            opcode: ins.op,
            needed: pops,
            have: d,
        });
    }
    let out_depth = d - pops + pushes;
    if out_depth > limit {
        return Err(VerifyError::StackOverflow {
            pc: ins.pc,
            opcode: ins.op,
            max_stack: body.max_stack,
        });
    }
    let out_scope = match scope_delta(ins.op) {
        1 => s.saturating_add(1),
        -1 => {
            if s <= body.scope_depth {
                return Err(VerifyError::ScopeUnderflow {
                    pc: ins.pc,
                    opcode: ins.op,
                });
            }
            s - 1
        }
        _ => s,
    };
    if out_scope > scope_limit {
        return Err(VerifyError::ScopeOverflow {
            pc: ins.pc,
            opcode: ins.op,
            max_scope: body.max_scope,
            peak: out_scope,
        });
    }
    // `returnvoid` in a declared non-void method is an error.
    // (`returnvalue` in a `:void` method is tolerated: the reference
    // codegen emits it and the reference verifier accepts the value,
    // coerced away.)
    if ins.op == 0x47 && kind == ReturnKind::Declared {
        return Err(VerifyError::ReturnTypeMismatch {
            pc: ins.pc,
            opcode: ins.op,
            declared_void: false,
        });
    }
    Ok(((out_depth, out_scope), d.max(out_depth)))
}

/// Run the depth analysis. Returns the peak operand depth seen on
/// reachable code. Tracks scope depth alongside operand depth:
/// entry scope is the body's declared initial depth, handlers
/// re-enter at that depth, joins min-merge both dimensions.
pub(crate) fn run(
    pool: &ConstantPool,
    instrs: &[Instr],
    body: &MethodBody,
    kind: ReturnKind,
    by_pc: &HashMap<usize, usize>,
) -> Result<u32, VerifyError> {
    if instrs.is_empty() {
        return Err(VerifyError::FallsOffEnd { pc: 0 });
    }
    // `(operand_depth, scope_depth)` at each instruction entry.
    let mut entry: Vec<Option<(u32, u32)>> = vec![None; instrs.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mark = |state: &mut Vec<Option<(u32, u32)>>,
                queue: &mut VecDeque<usize>,
                i: usize,
                d: (u32, u32)| {
        if state[i].is_none() {
            state[i] = Some(d);
            queue.push_back(i);
        }
    };
    mark(&mut entry, &mut queue, 0, (0, body.scope_depth));
    for e in &body.exceptions {
        if let Some(&i) = by_pc.get(&(e.target as usize)) {
            mark(&mut entry, &mut queue, i, (1, body.scope_depth));
        }
    }
    let mut peak: u32 = 0;
    // Tolerance: asc records `max_stack` from its own depth tracker
    // (label resets included) under the comment "off by 1"
    // (`ActionBlockEmitter` MethodBody call), and the reference verifier
    // accepts those headers. Allow one slot of slack here; the check
    // still bounds depth by the declared header. The same slack
    // applies to `max_scope` (asc resets its scope tracker at labels
    // via `saveStackDepth`/`restoreStackDepth`).
    let limit = body.max_stack.saturating_add(1);
    let scope_limit = body.max_scope.saturating_add(1);
    while let Some(i) = queue.pop_front() {
        let Some((d, s)) = entry[i] else {
            continue;
        };
        let ins = &instrs[i];
        let (out_state, peak_here) = step(pool, ins, body, kind, d, s, limit, scope_limit)?;
        peak = peak.max(peak_here);
        let (out_depth, out_scope) = out_state;
        for j in successors(ins, i, by_pc) {
            if j >= instrs.len() {
                return Err(VerifyError::FallsOffEnd { pc: ins.pc });
            }
            match entry[j] {
                None => {
                    entry[j] = Some((out_depth, out_scope));
                    queue.push_back(j);
                }
                Some(prev) => {
                    // Reference tolerance: asc's short-circuit epilogues
                    // and loop entries reach joins with differing junk
                    // depths and run on the reference verifier, which
                    // merges to the shallower depth. Min-merge stays
                    // conservative for underflow checks downstream
                    // (operand and scope dimensions alike).
                    let merged = (prev.0.min(out_depth), prev.1.min(out_scope));
                    if merged != prev {
                        entry[j] = Some(merged);
                        queue.push_back(j);
                    }
                }
            }
        }
    }
    Ok(peak)
}
