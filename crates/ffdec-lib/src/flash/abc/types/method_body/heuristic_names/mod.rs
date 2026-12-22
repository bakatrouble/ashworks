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

pub use name_table::{TYPE_BASE_NAMES, counter_name, type_base_name};

use crate::flash::helpers::utf8_helper::utf8_decode;
use name_table::RESERVED_WORDS;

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
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single per-body scan running the five rules in priority order"
)]
pub fn heuristic_local_names<S: std::hash::BuildHasher>(
    abc: &Rc<Abc>,
    body: &MethodBody,
    code: &Avm2Code,
    existing: &HashMap<i32, String, S>,
) -> HashMap<i32, String> {
    let instructions = &code.code;
    let mut reserved: HashSet<String> = existing.values().cloned().collect();
    reserved.insert("this".to_string());
    reserved.extend(RESERVED_WORDS.iter().map(|word| (*word).to_string()));
    let mut assigned: HashMap<i32, String> = HashMap::new();

    let claim = |candidate: &str, reserved: &mut HashSet<String>| -> String {
        if !reserved.contains(candidate) {
            reserved.insert(candidate.to_string());
            return candidate.to_string();
        }
        let mut suffix = 2u32;
        loop {
            let numbered = format!("{candidate}{suffix}");
            if !reserved.contains(&numbered) {
                reserved.insert(numbered.clone());
                return numbered;
            }
            suffix += 1;
        }
    };
    let assign = |reg: i32,
                  candidate: &str,
                  reserved: &mut HashSet<String>,
                  assigned: &mut HashMap<i32, String>| {
        if reg <= 0 || assigned.contains_key(&reg) || existing.contains_key(&reg) {
            return;
        }
        let name = claim(candidate, reserved);
        assigned.insert(reg, name);
    };

    // 1. Event-handler first parameter.
    let method = abc
        .methods
        .get(usize::try_from(body.method).unwrap_or(usize::MAX));
    if let Some(method) = method
        && let Some(&param_type) = method.params.first()
        && param_type != 0
        && let Some(type_name) = multiname_name(abc, param_type)
    {
        let segment = type_name
            .rsplit("::")
            .next()
            .unwrap_or(&type_name)
            .rsplit('.')
            .next()
            .unwrap_or(&type_name);
        let synthetic =
            !existing.contains_key(&1) || existing.get(&1).is_some_and(|name| name == "param1");
        if synthetic && (segment == "Event" || segment.ends_with("Event")) {
            let name = claim("event", &mut reserved);
            assigned.insert(1, name);
        }
    }

    // 2. Loop counters: constant-0 init (in
    // instruction order) + in-place mutation or
    // the getlocal/+1/setlocal idiom.
    let mut mutated: HashSet<i32> = HashSet::new();
    for ins in instructions {
        if let Some(reg) = mutated_local_reg(ins) {
            mutated.insert(reg);
        }
    }
    for window in instructions.windows(4) {
        if let (Some(reg), Some(1)) = (getlocal_reg(&window[0]), pushed_int(abc, &window[1]))
            && window[2].definition.name == "add"
            && setlocal_reg(&window[3]) == Some(reg)
        {
            mutated.insert(reg);
        }
    }
    let mut counter_regs: Vec<i32> = Vec::new();
    for (index, ins) in instructions.iter().enumerate() {
        if pushed_int(abc, ins) == Some(0)
            && let Some(reg) = following_setlocal(instructions, index)
            && reg > 0
            && mutated.contains(&reg)
            && !counter_regs.contains(&reg)
        {
            counter_regs.push(reg);
        }
    }
    for (index, &reg) in counter_regs.iter().enumerate() {
        let candidate = counter_name(index);
        assign(reg, &candidate, &mut reserved, &mut assigned);
    }

    // 3. Length assignments -> count.
    for (index, ins) in instructions.iter().enumerate() {
        if ins.definition.name == "getproperty"
            && let Some(&operand) = ins.operands.first()
            && operand > 0
            && name_at(abc, operand).as_deref() == Some("length")
            && let Some(reg) = following_setlocal(instructions, index)
        {
            assign(reg, "count", &mut reserved, &mut assigned);
        }
    }

    // 4. Type-based definitions.
    for (index, ins) in instructions.iter().enumerate() {
        let type_name: Option<String> = match ins.definition.name {
            "constructprop" => ins
                .operands
                .first()
                .copied()
                .filter(|operand| *operand > 0)
                .and_then(|operand| name_at(abc, operand)),
            "construct" => construct_type_name(abc, instructions, index),
            "coerce" | "astype" => ins
                .operands
                .first()
                .copied()
                .filter(|operand| *operand > 0)
                .and_then(|operand| name_at(abc, operand)),
            "coerce_b" => Some("Boolean".to_string()),
            "coerce_d" => Some("Number".to_string()),
            "coerce_i" => Some("int".to_string()),
            "coerce_o" => Some("Object".to_string()),
            "coerce_s" => Some("String".to_string()),
            "coerce_u" => Some("uint".to_string()),
            "newcatch" => ins
                .operands
                .first()
                .copied()
                .filter(|operand| *operand >= 0)
                .and_then(|operand| usize::try_from(operand).ok())
                .and_then(|idx| body.exceptions.get(idx))
                .and_then(|entry| multiname_name(abc, entry.type_name)),
            _ => None,
        };
        if let Some(type_name) = type_name
            && let Some(candidate) = type_base_name(&type_name)
            && let Some(reg) = following_setlocal(instructions, index)
        {
            assign(reg, &candidate, &mut reserved, &mut assigned);
        }
    }

    // 5. Returned variable -> result (last
    // resort: rules above already claimed the
    // register when more specific evidence won).
    for reg in returned_regs(instructions) {
        assign(reg, "result", &mut reserved, &mut assigned);
    }

    assigned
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
