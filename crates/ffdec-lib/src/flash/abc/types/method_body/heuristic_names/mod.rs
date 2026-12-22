// SPDX-License-Identifier: LGPL-3.0-or-later
//! Opt-in heuristic names for unnamed AS3 locals
//! (port-only extension, no Java
//! counterpart — Java's `Configuration.registerNameFormat`
//! shipped default `_loc%d_` is the seam this hooks).
//! Flag OFF (the default everywhere) never calls
//! this module, so current output is unchanged.
//!
//! The engine is a pure per-body function over the
//! body's instruction stream: deterministic and
//! thread-order independent (sequential and
//! parallel batch renders agree). It only ever
//! names registers the ABC/debug info did not —
//! `local_reg_names` entries and register 0
//! (`this`) are preserved, with one exception:
//! a synthetic `param1` placeholder (no ABC
//! parameter name) whose declared type is an
//! `Event` subclass may be replaced by `event`.
//! Heuristic names are inserted into the same
//! `local_reg_names` map, so they still flow
//! through the `identifiers_deobfuscation` print
//! path at render time.
//!
//! Rules, in priority order (first assignment
//! to a register wins):
//! 1. Event handler: first parameter typed
//!    `Event` or `*Event` -> `event`.
//! 2. Loop counters: register initialized to
//!    constant 0 and incremented/decremented
//!    somewhere in the body -> `i`, `j`, `k`,
//!    ... by first initialization order.
//! 3. Length assignments: `getproperty length`
//!    stored to the register -> `count`.
//! 4. Type-based: `construct` / `constructprop`
//!    / `coerce` / `astype` / `newcatch`
//!    defining the register -> camelCase type
//!    base name (explicit table below, generic
//!    lower-camel fallback).
//! 5. Returned variable (binbun_decompile
//!    ladder rung, adopted as last-resort
//!    fallback): `getlocal reg` immediately
//!    before `returnvalue` -> `result`.
//!    Callee-parameter-name evidence from the
//!    same ladder is deferred to a v2
//!    graph-based pass: at this seam it would
//!    need argument-position stack tracking
//!    plus cross-ABC callee param names
//!    (framework callees are not in this ABC).
//!
//! Collisions: a candidate already used by a
//! parameter/existing local/another heuristic
//! name, or an AS3 keyword, gets a numeric
//! suffix (`count`, `count2`, ...). AS2 naming
//! (`SharedRegNames` / `reg{n}`) is a separate
//! seam and out of scope for v1.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;

pub mod name_table;
pub mod walk;

pub use name_table::{TYPE_BASE_NAMES, counter_name, type_base_name};

use crate::flash::helpers::utf8_helper::utf8_decode;
use name_table::RESERVED_WORDS;
use walk::HeuristicWalk;

/// Resolved local-register operand of a
/// `setlocal*`/`getlocal*` instruction.
fn plain_local_reg(ins: &Avm2Instruction, prefix: &str) -> Option<i32> {
    let rest = ins.definition.name.strip_prefix(prefix)?;
    if rest.is_empty() {
        ins.operands.first().copied()
    } else if rest.len() == 1 {
        rest.chars()
            .next()?
            .to_digit(10)
            .map(|d| i32::try_from(d).unwrap_or(0))
    } else {
        None
    }
}

fn setlocal_reg(ins: &Avm2Instruction) -> Option<i32> {
    plain_local_reg(ins, "setlocal")
}

fn getlocal_reg(ins: &Avm2Instruction) -> Option<i32> {
    plain_local_reg(ins, "getlocal")
}

/// Register mutated in place (`inclocal*` /
/// `declocal`).
fn mutated_local_reg(ins: &Avm2Instruction) -> Option<i32> {
    match ins.definition.name {
        "inclocal" | "inclocal_i" | "declocal" => ins.operands.first().copied(),
        "inclocal_p" => ins.operands.get(1).copied(),
        _ => None,
    }
}

/// Multiname name at a signed operand index.
fn name_at(abc: &Abc, operand: i32) -> Option<String> {
    u32::try_from(operand)
        .ok()
        .and_then(|index| multiname_name(abc, index))
}

/// Integer constant pushed by `ins`, when any.
#[expect(
    clippy::cast_possible_truncation,
    reason = "value already filtered to integral doubles; only 0/1 compared"
)]
fn pushed_int(abc: &Abc, ins: &Avm2Instruction) -> Option<i64> {
    let operand = ins.operands.first().copied()?;
    match ins.definition.name {
        "pushbyte" | "pushshort" => Some(i64::from(operand)),
        "pushint" | "pushuint" => usize::try_from(operand)
            .ok()
            .and_then(|idx| abc.pool.strings.get(idx))
            .and_then(|bytes| String::from_utf8_lossy(bytes).trim().parse::<i64>().ok()),
        "pushdouble" => usize::try_from(operand)
            .ok()
            .and_then(|idx| abc.pool.doubles.get(idx))
            .map(|bits| f64::from_bits(*bits))
            .filter(|value| value.fract() == 0.0)
            .map(|value| value as i64),
        _ => None,
    }
}

/// Multiname's plain name string (base name for
/// `TypeName`), resolved one level for generics.
fn multiname_name(abc: &Abc, index: u32) -> Option<String> {
    let multiname = abc.pool.multinames.get(usize::try_from(index).ok()?)?;
    let name_index = match multiname {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::RTQName { name, .. }
        | Multiname::RTQNameA { name, .. }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. }
        | Multiname::TypeName { name, .. } => *name,
        // Late-bound multinames carry no static name.
        Multiname::RTQNameL
        | Multiname::RTQNameLA
        | Multiname::MultinameL { .. }
        | Multiname::MultinameLA { .. } => return None,
    };
    if matches!(multiname, Multiname::TypeName { .. }) {
        // `name` indexes the base multiname.
        return multiname_name(abc, name_index);
    }
    usize::try_from(name_index)
        .ok()
        .and_then(|idx| abc.pool.strings.get(idx))
        .map(|bytes| utf8_decode(bytes))
}

/// Register stored to immediately after
/// instruction `at` (one `dup` skip allowed).
fn following_setlocal(code: &[Avm2Instruction], at: usize) -> Option<i32> {
    let next = code.get(at + 1)?;
    if next.definition.name == "dup" {
        return code.get(at + 2).and_then(setlocal_reg);
    }
    setlocal_reg(next)
}

/// Heuristic names for the unnamed registers of
/// one body (see module doc). Returns only new
/// assignments (plus a possible synthetic
/// `param1` replacement), ready to merge into
/// the caller's `local_reg_names` map.
#[must_use]
pub fn heuristic_local_names<S: std::hash::BuildHasher>(
    abc: &Rc<Abc>,
    body: &MethodBody,
    code: &Avm2Code,
    existing: &HashMap<i32, String, S>,
) -> HashMap<i32, String> {
    let mut reserved: HashSet<String> = existing.values().cloned().collect();
    reserved.insert("this".to_string());
    reserved.extend(RESERVED_WORDS.iter().map(|word| (*word).to_string()));
    let mut walk = HeuristicWalk {
        abc,
        instructions: &code.code,
        existing,
        reserved,
        assigned: HashMap::new(),
    };
    walk.event_param_hint(body);
    walk.loop_counter_hints();
    walk.length_hints();
    walk.type_hints(body);
    walk.returned_hints();
    walk.assigned
}

/// Registers whose value is returned directly
/// (`getlocal reg` immediately before
/// `returnvalue`), in instruction order.
fn returned_regs(instructions: &[Avm2Instruction]) -> Vec<i32> {
    let mut regs = Vec::new();
    for index in 0..instructions.len().saturating_sub(1) {
        if instructions[index + 1].definition.name == "returnvalue"
            && let Some(reg) = getlocal_reg(&instructions[index])
            && !regs.contains(&reg)
        {
            regs.push(reg);
        }
    }
    regs
}

/// Type of a `construct` at `at`: the nearest
/// preceding `findpropstrict` / `findpropglobal`
/// / `getlex` within a short backward scan
/// (argument pushes sit between class lookup
/// and `construct` in `new X(args)` sequences).
fn construct_type_name(abc: &Abc, instructions: &[Avm2Instruction], at: usize) -> Option<String> {
    for back in (0..at.min(8)).rev() {
        let ins = &instructions[back];
        match ins.definition.name {
            "findpropstrict" | "findpropglobal" | "getlex" => {
                return ins
                    .operands
                    .first()
                    .copied()
                    .filter(|operand| *operand > 0)
                    .and_then(|operand| name_at(abc, operand));
            }
            name if name.starts_with("call") || name.starts_with("construct") => return None,
            _ => {}
        }
    }
    None
}
