// SPDX-License-Identifier: LGPL-3.0-or-later
//! Verifier-lite: structural checks over every method body.
//!
//! Runs as the Verify stage of [`crate::merge::transplant_replace`] on the
//! merged ABC before it commits. For every method body it checks that every
//! pool/method/class code operand indexes its table, every branch and
//! `lookupswitch` target lands on an instruction boundary, every exception
//! bound lies on a boundary (or at code end), and the body owner indexes a
//! method. Failures are [`Valve::Verify`] (exit 3: the caller falls back to
//! FFDec).
//!
//! Garbage tolerance mirrors `delete/remove.rs` `check_dangling_refs`:
//! damage already present in the pre-transplant input stays tolerated (dead
//! code the player accepts — e.g. the wild `newclass 1179647`, or a
//! real-world `jump` past code end in an uncalled method the player never
//! verifies); only newly-appearing failures fail. Index refs compare
//! value-against-table-sizes; branch targets compare per-body failure sets
//! (merge fixups shift offsets, so values alone cannot align input with
//! output — but opcodes and instruction order survive the merge, which is
//! what the failure keys use).
use crate::cast;
use crate::codec::{CodeModel, decode, insn_width};
use crate::delete::Valve;
use ash_abc_core::operands::{PoolDomain, is_branch};
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use swf::avm2::types::AbcFile;
use swf::avm2::types::MethodBody;

/// Pre-transplant table sizes for the garbage comparison: a ref that was
/// already out of range here is pre-existing damage, not ours.
#[derive(Clone, Copy, Debug)]
pub struct InputSizes {
    /// Max valid wire index per pool (0 == null, always valid).
    pub strings: u32,
    /// Max valid wire index per pool (0 == null, always valid).
    pub ints: u32,
    /// Max valid wire index per pool (0 == null, always valid).
    pub uints: u32,
    /// Max valid wire index per pool (0 == null, always valid).
    pub doubles: u32,
    /// Max valid wire index per pool (0 == null, always valid).
    pub namespaces: u32,
    /// Max valid wire index per pool (0 == null, always valid).
    pub multinames: u32,
    /// Exclusive bound for 0-based method positions.
    pub methods: u32,
    /// Exclusive bound for 0-based class positions.
    pub classes: u32,
}

impl InputSizes {
    /// Snapshot the table sizes of `abc`.
    #[must_use]
    pub fn of(abc: &AbcFile) -> Self {
        Self {
            strings: cast::to_u32(abc.constant_pool.strings.len()),
            ints: cast::to_u32(abc.constant_pool.ints.len()),
            uints: cast::to_u32(abc.constant_pool.uints.len()),
            doubles: cast::to_u32(abc.constant_pool.doubles.len()),
            namespaces: cast::to_u32(abc.constant_pool.namespaces.len()),
            multinames: cast::to_u32(abc.constant_pool.multinames.len()),
            methods: cast::to_u32(abc.methods.len()),
            classes: cast::to_u32(abc.classes.len()),
        }
    }
}

/// One branch/exception target failure, keyed to survive the merge: the
/// opcode skeleton plus the failing position. Operand values and widths
/// change under remapping (with fixups); opcodes and instruction order do
/// not, so a pre-existing failure matches its output twin.
#[derive(PartialEq, Eq, Hash)]
struct TargetFailure {
    skeleton: u64,
    position: u32,
    kind: u8,
}

/// Opcode skeleton of a decoded body: instruction count and order.
/// Deterministic within one run (in-memory comparison only).
fn skeleton(model: &CodeModel) -> u64 {
    let mut h = DefaultHasher::new();
    model.insns.len().hash(&mut h);
    for ins in &model.insns {
        ins.op.hash(&mut h);
    }
    h.finish()
}

/// FFDec `IfTypeIns` implementors (`JumpIns` included); `lookupswitch`
/// (0x1b) is handled separately below.
/// App-side bound, input-side bound, and wire style for one operand pool.
/// PoolDomain axes are 1-based on the wire (`Some` arm); method/class axes are
/// 0-based positions. `None` for non-indexed pools.
fn bounds_for(
    pool: PoolDomain,
    app: &AbcFile,
    input: &InputSizes,
) -> Option<(&'static str, u32, u32, bool)> {
    let cp = &app.constant_pool;
    Some(match pool {
        PoolDomain::String => (
            "string",
            cast::to_u32(cp.strings.len()),
            input.strings,
            true,
        ),
        PoolDomain::Int => ("int", cast::to_u32(cp.ints.len()), input.ints, true),
        PoolDomain::UInt => ("uint", cast::to_u32(cp.uints.len()), input.uints, true),
        PoolDomain::Double => (
            "double",
            cast::to_u32(cp.doubles.len()),
            input.doubles,
            true,
        ),
        PoolDomain::Namespace => (
            "namespace",
            cast::to_u32(cp.namespaces.len()),
            input.namespaces,
            true,
        ),
        PoolDomain::Multiname => (
            "multiname",
            cast::to_u32(cp.multinames.len()),
            input.multinames,
            true,
        ),
        PoolDomain::Method => (
            "method",
            cast::to_u32(app.methods.len()),
            input.methods,
            false,
        ),
        PoolDomain::Class => (
            "class",
            cast::to_u32(app.classes.len()),
            input.classes,
            false,
        ),
        PoolDomain::Raw
        | PoolDomain::Unsupported
        | PoolDomain::NamespaceSet
        | PoolDomain::Metadata => return None,
    })
}

/// Check one indexed operand; only newly out-of-range refs fail.
fn check_operand(
    pool: PoolDomain,
    op: u8,
    value: u32,
    app: &AbcFile,
    input: &InputSizes,
    bi: usize,
    method: u32,
) -> Result<(), Valve> {
    if pool == PoolDomain::Unsupported {
        if value != 0 {
            return Err(Valve::Verify {
                detail: format!(
                    "body {bi} method {method}: op 0x{op:02x} version-gated numeric pool operand"
                ),
            });
        }
        return Ok(());
    }
    let Some((axis, app_len, input_len, pool_style)) = bounds_for(pool, app, input) else {
        return Ok(());
    };
    let out_now = if pool_style {
        value > app_len
    } else {
        value >= app_len
    };
    if out_now {
        let was_out = if pool_style {
            value > input_len
        } else {
            value >= input_len
        };
        if !was_out {
            return Err(Valve::Verify {
                detail: format!(
                    "body {bi} method {method}: op 0x{op:02x} {axis} index {value} out of range (len {app_len})"
                ),
            });
        }
    }
    Ok(())
}

/// Collect every body with an in-range but off-boundary target (branch,
/// switch, or exception bound). Out-of-range targets are dead-code
/// garbage, not failures — the caller diffs against the input set.
fn target_failures(abc: &AbcFile) -> HashSet<TargetFailure> {
    let mut out = HashSet::new();
    for body in &abc.method_bodies {
        let model = decode(&body.code, abc.minor_version);
        let end = cast::to_i64(body.code.len());
        let bounds: HashSet<i64> = model
            .insns
            .iter()
            .map(|ins| ins.addr)
            .chain(std::iter::once(end))
            .collect();
        let hit = |t: i64| t >= 0 && t <= end && !bounds.contains(&t);
        let skel = skeleton(&model);
        for (k, ins) in model.insns.iter().enumerate() {
            let pos = cast::to_u32(k);
            if is_branch(ins.op) {
                let base = ins.addr + cast::to_i64(insn_width(ins));
                let target = base + i64::from(cast::wrap_i32(ins.ops[0].value));
                if hit(target) {
                    out.insert(TargetFailure {
                        skeleton: skel,
                        position: pos,
                        kind: 0,
                    });
                }
            } else if ins.op == ash_abc_core::op::OP_LOOKUPSWITCH {
                // operands[0] = default, [1] = count, [2..] cases.
                let mut bad = false;
                for (j, o) in ins.ops.iter().enumerate() {
                    if j == 1 {
                        continue; // case count, not a target.
                    }
                    if hit(ins.addr + i64::from(cast::wrap_i32(o.value))) {
                        bad = true;
                    }
                }
                if bad {
                    out.insert(TargetFailure {
                        skeleton: skel,
                        position: pos,
                        kind: 1,
                    });
                }
            }
        }
        for (ei, e) in body.exceptions.iter().enumerate() {
            let pos = cast::to_u32(ei);
            for (kind, v) in [(2, e.from_offset), (3, e.to_offset), (4, e.target_offset)] {
                if hit(i64::from(v)) {
                    out.insert(TargetFailure {
                        skeleton: skel,
                        position: pos,
                        kind,
                    });
                }
            }
        }
    }
    out
}

/// Verify one method body's code (operands plus branch targets) and its
/// exception bounds. Target failures fail only when absent from the input
/// set (pre-existing damage stays tolerated).
fn verify_method_code(
    app: &AbcFile,
    input: &InputSizes,
    known: &HashSet<TargetFailure>,
    bi: usize,
    method: u32,
    body: &MethodBody,
) -> Result<(), Valve> {
    let model = decode(&body.code, app.minor_version);
    let end = cast::to_i64(body.code.len());
    let bounds: HashSet<i64> = model
        .insns
        .iter()
        .map(|ins| ins.addr)
        .chain(std::iter::once(end))
        .collect();
    let hit = |t: i64| t >= 0 && t <= end && !bounds.contains(&t);
    let skel = skeleton(&model);
    for ins in &model.insns {
        for o in &ins.ops {
            check_operand(o.pool, ins.op, o.value, app, input, bi, method)?;
        }
    }
    for (k, ins) in model.insns.iter().enumerate() {
        let pos = cast::to_u32(k);
        if is_branch(ins.op) {
            let base = ins.addr + cast::to_i64(insn_width(ins));
            let target = base + i64::from(cast::wrap_i32(ins.ops[0].value));
            if hit(target)
                && !known.contains(&TargetFailure {
                    skeleton: skel,
                    position: pos,
                    kind: 0,
                })
            {
                return Err(Valve::Verify {
                    detail: format!(
                        "body {bi} method {method}: branch targets {target}, not an instruction boundary"
                    ),
                });
            }
        } else if ins.op == ash_abc_core::op::OP_LOOKUPSWITCH {
            let mut bad = None;
            for (j, o) in ins.ops.iter().enumerate() {
                if j == 1 {
                    continue; // case count, not a target.
                }
                let target = ins.addr + i64::from(cast::wrap_i32(o.value));
                if hit(target) {
                    bad = Some(target);
                }
            }
            if let Some(target) = bad
                && !known.contains(&TargetFailure {
                    skeleton: skel,
                    position: pos,
                    kind: 1,
                })
            {
                return Err(Valve::Verify {
                    detail: format!(
                        "body {bi} method {method}: lookupswitch targets {target}, not an instruction boundary"
                    ),
                });
            }
        }
    }
    for (ei, e) in body.exceptions.iter().enumerate() {
        let pos = cast::to_u32(ei);
        for (kind, which, v) in [
            (2, "from", e.from_offset),
            (3, "to", e.to_offset),
            (4, "target", e.target_offset),
        ] {
            if hit(i64::from(v))
                && !known.contains(&TargetFailure {
                    skeleton: skel,
                    position: pos,
                    kind,
                })
            {
                return Err(Valve::Verify {
                    detail: format!(
                        "body {bi} method {method}: exception {ei} {which} offset {v}, not an instruction boundary"
                    ),
                });
            }
        }
    }
    Ok(())
}

/// Verify every method body of the merged ABC against the pre-transplant
/// input: index refs compare against the input table sizes, branch targets
/// against the input failure set. Only newly-appearing damage fails.
pub fn verify_abc(app: &AbcFile, input: &AbcFile) -> Result<(), Valve> {
    let sizes = InputSizes::of(input);
    let known = target_failures(input);
    for (bi, body) in app.method_bodies.iter().enumerate() {
        let method = body.method.as_u30();
        if method >= cast::to_u32(app.methods.len()) && method < cast::to_u32(input.methods.len()) {
            return Err(Valve::Verify {
                detail: format!(
                    "body {bi}: owner method {method} indexes no method (len {})",
                    app.methods.len()
                ),
            });
        }
        verify_method_code(app, &sizes, &known, bi, method, body)?;
    }
    Ok(())
}
