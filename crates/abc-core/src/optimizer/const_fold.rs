//! Constant folding: literal int arithmetic/comparisons whose
//! result is provable without any type/coercion reasoning (see
//! `docs/workflow/optimizer-passes.md` § Constant folding).
//!
//! A fold fires only when every operand is a literal int push
//! (`pushbyte`/`pushshort`/`pushint`) in the same reachable basic
//! block and the operator cannot throw, coerce user code, or
//! produce a value outside the representable result shape:
//!
//! - `add`/`subtract`/`multiply` (typed `_i` and untyped) fold
//!   only when the exact `i32` result fits — overflow declines
//!   (AVM2 would produce a double, which this pass never pushes).
//!   Untyped ops on two int literals are numeric by construction
//!   (the string-concat arm of `add` needs a String operand).
//! - `divide` folds only exact quotients with a nonzero divisor
//!   and dividend (signed-zero and Infinity/NaN results decline);
//!   `modulo` declines a zero divisor and `-0` results.
//! - shifts/bitwise ops are total `i32` ops; `urshift` folds only
//!   results that fit `i32` (a `uint` result is never re-encoded
//!   as an `int`).
//! - comparisons (`equals`, `strictequals`, `less_than`, …) on two
//!   int literals are plain numeric comparisons — no NaN, no
//!   loose-equality coercion of objects/strings is possible.
//! - `negate` declines `0` (signed zero) and `i32::MIN`;
//!   `negate_i`, `not`, `bitnot` are total on `i32`.
//!
//! Everything else declines pair-by-pair: `pushdouble`/`pushuint`/
//! `pushstring` operands (coercion/concat semantics), `getlocal`
//! operands (unknown value), conversions between pushes and the
//! operator (no look-through), cross-block patterns, handler
//! targets, and coverage boundaries. The first push becomes the
//! folded push; the remaining pattern instructions are deleted
//! through the shared removal engine, and frames are rebuilt and
//! re-validated after every iteration.

#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "literal operands are decoded u32 bit patterns reinterpreted as ints, per the ABC wire format"
)]

use std::collections::HashSet;

use crate::constant_pool::ConstantPool;
use crate::op::{
    OP_ADD, OP_ADD_I, OP_BITAND, OP_BITNOT, OP_BITOR, OP_BITXOR, OP_DIVIDE, OP_EQUALS,
    OP_GREATEREQUALS, OP_GREATERTHAN, OP_LESSEQUALS, OP_LESSTHAN, OP_LSHIFT, OP_MODULO,
    OP_MULTIPLY, OP_MULTIPLY_I, OP_NEGATE, OP_NEGATE_I, OP_NOT, OP_PUSHBYTE, OP_PUSHDOUBLE,
    OP_PUSHFALSE, OP_PUSHINT, OP_PUSHNAMESPACE, OP_PUSHNAN, OP_PUSHNULL, OP_PUSHSHORT,
    OP_PUSHSTRING, OP_PUSHTRUE, OP_PUSHUINT, OP_PUSHUNDEFINED, OP_RSHIFT, OP_STRICTEQUALS,
    OP_SUBTRACT, OP_SUBTRACT_I, OP_URSHIFT,
};

use super::analysis::validate;
use super::ir::{IrError, IrInstr, IrMethod};
use super::passes::PassOutcome;
use super::rewrite::{Removal, covering_exceptions, rebuild, remove_instructions};

/// Pass name reported in `super::OptimizeReport`.
pub const PASS_CONST_FOLD: &str = "const-fold";

/// The `i32` value of a literal int push, or `None` for any other
/// instruction (including pool pushes whose index is out of
/// bounds: `validate` does not check pool bounds, so this pass
/// declines instead of guessing).
pub(crate) fn int_literal_value(pool: &ConstantPool, ins: &IrInstr) -> Option<i32> {
    match ins.op {
        OP_PUSHBYTE => Some(i32::from(ins.a() as u8 as i8)),
        OP_PUSHSHORT => Some(ins.a() as i32),
        OP_PUSHINT => pool.ints.get(ins.a() as usize).copied(),
        _ => None,
    }
}

/// AS3 truthiness of a literal push, or `None` for any other
/// instruction. Shared with `super::const_branch`: every producer
/// here is a compile-time constant whose conversion to boolean
/// runs no user code (`Boolean("") == false`, `Boolean(NaN) ==
/// false`, namespaces are objects and always truthy).
pub(crate) fn literal_truthiness(pool: &ConstantPool, ins: &IrInstr) -> Option<bool> {
    match ins.op {
        OP_PUSHNULL | OP_PUSHUNDEFINED | OP_PUSHFALSE | OP_PUSHNAN => Some(false),
        OP_PUSHTRUE | OP_PUSHNAMESPACE => Some(true),
        OP_PUSHBYTE => Some(ins.a() != 0),
        OP_PUSHSHORT => Some((ins.a() as i32) != 0),
        OP_PUSHINT => pool.ints.get(ins.a() as usize).map(|v| *v != 0),
        OP_PUSHUINT => pool.uints.get(ins.a() as usize).map(|v| *v != 0),
        OP_PUSHDOUBLE => pool.doubles.get(ins.a() as usize).map(|bits| {
            let v = f64::from_bits(*bits);
            v != 0.0 && !v.is_nan()
        }),
        OP_PUSHSTRING => pool.strings.get(ins.a() as usize).map(|s| !s.is_empty()),
        _ => None,
    }
}

fn push_int(v: i32) -> (u8, Vec<u32>) {
    if (-128..=127).contains(&v) {
        (OP_PUSHBYTE, vec![u32::from(v as i8 as u8)])
    } else {
        (OP_PUSHSHORT, vec![v as u32])
    }
}

fn push_bool(b: bool) -> (u8, Vec<u32>) {
    (if b { OP_PUSHTRUE } else { OP_PUSHFALSE }, Vec::new())
}

fn fold_binary(op: u8, a: i32, b: i32) -> Option<(u8, Vec<u32>)> {
    let int = |v: i32| Some(push_int(v));
    match op {
        OP_ADD | OP_ADD_I => int(a.checked_add(b)?),
        OP_SUBTRACT | OP_SUBTRACT_I => int(a.checked_sub(b)?),
        OP_MULTIPLY | OP_MULTIPLY_I => int(a.checked_mul(b)?),
        OP_DIVIDE => {
            // Exact quotients only: a zero divisor yields
            // Infinity/NaN, a zero dividend can yield -0.
            if b == 0 || a == 0 || a.checked_rem(b)? != 0 {
                return None;
            }
            int(a.checked_div(b)?)
        }
        OP_MODULO => {
            let r = a.checked_rem(b)?;
            // -0 results (sign of the dividend) are not ints.
            (r != 0 || a >= 0).then(|| push_int(r))
        }
        OP_BITAND => int(a & b),
        OP_BITOR => int(a | b),
        OP_BITXOR => int(a ^ b),
        OP_LSHIFT => int(a.wrapping_shl(b as u32)),
        OP_RSHIFT => int(a.wrapping_shr(b as u32)),
        OP_URSHIFT => {
            let r = (a as u32).wrapping_shr(b as u32);
            u32::try_from(i32::MAX).ok().filter(|max| r <= *max)?;
            int(r as i32)
        }
        OP_EQUALS | OP_STRICTEQUALS => Some(push_bool(a == b)),
        OP_LESSTHAN => Some(push_bool(a < b)),
        OP_LESSEQUALS => Some(push_bool(a <= b)),
        OP_GREATERTHAN => Some(push_bool(a > b)),
        OP_GREATEREQUALS => Some(push_bool(a >= b)),
        _ => None,
    }
}

fn fold_unary(op: u8, a: i32) -> Option<(u8, Vec<u32>)> {
    match op {
        OP_NEGATE_I => Some(push_int(a.checked_neg()?)),
        OP_NEGATE => {
            // `negate` produces a double: -0 (a == 0) and 2^31
            // (a == i32::MIN) are not representable as ints here.
            if a == 0 || a == i32::MIN {
                return None;
            }
            Some(push_int(-a))
        }
        OP_NOT => Some(push_bool(a == 0)),
        OP_BITNOT => Some(push_int(!a)),
        _ => None,
    }
}

/// Proof obligations for a pattern span (same shape as pure-pop):
/// one reachable block, producer not a handler target, identical
/// covering-exception sets across the span.
fn span_is_foldable(
    ir: &IrMethod,
    handlers: &HashSet<u32>,
    covering: &[Vec<u32>],
    start: usize,
    len: usize,
) -> bool {
    let idx = |k: usize| u32::try_from(start + k).unwrap_or(u32::MAX);
    let Some(first) = ir.block_of(idx(0)) else {
        return false;
    };
    if handlers.contains(&idx(0)) || !ir.blocks[first as usize].reachable {
        return false;
    }
    (0..len).all(|k| ir.block_of(idx(k)) == Some(first) && covering[start + k] == covering[start])
}

fn replacement(orig_pc: usize, folded: (u8, Vec<u32>)) -> IrInstr {
    IrInstr {
        op: folded.0,
        operands: folded.1,
        branch: None,
        switch: None,
        debug: None,
        orig_pc,
    }
}

/// One folding sweep: collect every non-overlapping pattern, apply
/// all replacements, then delete the consumed tails through the
/// removal engine. `PassOutcome::simplified` counts patterns.
fn fold_once(pool: &ConstantPool, ir: &IrMethod) -> Result<PassOutcome, IrError> {
    validate(ir)?;
    let handlers: HashSet<u32> = ir
        .exceptions
        .iter()
        .filter_map(|e| (*e).handler_instr())
        .collect();
    let covering = covering_exceptions(ir);
    let mut instrs = ir.instrs.clone();
    let mut remove = vec![false; ir.instrs.len()];
    let mut simplified: u32 = 0;
    let mut i = 0;
    while i < ir.instrs.len() {
        let binary = (i + 2 < ir.instrs.len())
            .then(|| {
                let a = int_literal_value(pool, &ir.instrs[i])?;
                let b = int_literal_value(pool, &ir.instrs[i + 1])?;
                fold_binary(ir.instrs[i + 2].op, a, b)
            })
            .flatten();
        let unary = (binary.is_none() && i + 1 < ir.instrs.len())
            .then(|| fold_unary(ir.instrs[i + 1].op, int_literal_value(pool, &ir.instrs[i])?))
            .flatten();
        let (folded, consumed) = match (binary, unary) {
            (Some(f), None) => (f, 3),
            (None, Some(f)) => (f, 2),
            _ => {
                i += 1;
                continue;
            }
        };
        if !span_is_foldable(ir, &handlers, &covering, i, consumed) {
            i += 1;
            continue;
        }
        let orig_pc = ir.instrs[i].orig_pc;
        instrs[i] = replacement(orig_pc, folded);
        for slot in &mut remove[i + 1..i + consumed] {
            *slot = true;
        }
        simplified = simplified.saturating_add(1);
        i += consumed;
    }
    if simplified == 0 {
        return Ok(PassOutcome {
            ir: ir.clone(),
            changed: false,
            removed: 0,
            retargeted: 0,
            simplified: 0,
            skipped: None,
        });
    }
    let intermediate = rebuild(pool, ir, instrs, ir.exceptions.clone())?;
    match remove_instructions(pool, &intermediate, &remove)? {
        Removal::Removed(new_ir, removed) => Ok(PassOutcome {
            ir: new_ir,
            changed: true,
            removed,
            retargeted: 0,
            simplified,
            skipped: None,
        }),
        Removal::Skipped(reason) => Ok(PassOutcome {
            ir: ir.clone(),
            changed: false,
            removed: 0,
            retargeted: 0,
            simplified: 0,
            skipped: Some(reason),
        }),
    }
}

/// Fold every provable literal pattern to a fixpoint (each sweep
/// strictly deletes instructions, so this terminates; chains like
/// `((1 + 2) + 3)` collapse over sweeps).
pub fn fold_constants(pool: &ConstantPool, ir: &IrMethod) -> Result<PassOutcome, IrError> {
    let mut cur = ir.clone();
    let mut total_removed: u32 = 0;
    let mut total_simplified: u32 = 0;
    loop {
        let out = fold_once(pool, &cur)?;
        if !out.changed {
            return Ok(PassOutcome {
                ir: cur,
                changed: total_simplified > 0,
                removed: total_removed,
                retargeted: 0,
                simplified: total_simplified,
                skipped: if total_simplified > 0 {
                    None
                } else {
                    out.skipped
                },
            });
        }
        total_removed = total_removed.saturating_add(out.removed);
        total_simplified = total_simplified.saturating_add(out.simplified);
        cur = out.ir;
    }
}
