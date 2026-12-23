// SPDX-License-Identifier: LGPL-3.0-or-later
//! Read-only obfuscation-pattern counters for
//! `ffdec check` (corpus measurement; feeds
//! the backlog decision).
//!
//! The deobfuscators are not ported yet, so this is a
//! signature measurement over the decoded AVM2
//! instruction stream, not a with/without run. Counts
//! are BODIES exhibiting each pattern (never files):
//!
//! - `obf_dupbinop`: a run of >= 3 consecutive
//!   `dup` + binary-op pairs (the dup-chain shape
//!   behind the slowdowns).
//! - `obf_junkjump`: a jump/branch onto the next
//!   instruction (target == fall-through address),
//!   or an unreachable run after an unconditional
//!   transfer (`jump`/`lookupswitch`/`return*`/
//!   `throw`) whose head is nobody's jump target.
//! - `obf_constcond`: a conditional branch whose
//!   immediately preceding instruction is a constant
//!   push (opaque-predicate-shaped).
//! - `simplify_diff` (proxy): an arithmetic binop
//!   whose two immediately preceding instructions
//!   are both constant pushes — exactly the shape
//!   `Configuration.simplifyExpressions` folds
//!   (AVM2Code.java:1938). A full both-ways
//!   decompile is not done: the gate is a
//!   process-wide cell read by parallel workers, so
//!   toggling it per body would race and double the
//!   sweep cost. This proxy over-counts slightly
//!   (not every such binop survives to a simplify
//!   site) and is reported as a proxy.
//!
//! The scan never affects the check outcome: decode
//! or scan failures degrade to zero counts for the
//! affected block/body.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions as op;
use ffdec_lib::graph::graph_source_item::GraphSourceItem;

/// Per-file obfuscation BODY counts (the
/// `obf_dupbinop` / `obf_junkjump` / `obf_constcond` /
/// `simplify_diff` JSON fields).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ObfuscationCounts {
    /// Bodies with a >= 3 dup+binop run.
    pub dupbinop: usize,
    /// Bodies with a junk jump or unreachable run.
    pub junkjump: usize,
    /// Bodies with a constant-fed conditional branch.
    pub constcond: usize,
    /// Bodies with a constant-constant arithmetic
    /// binop (simplify proxy; see module docs).
    pub simplify_diff: usize,
}

/// Minimum consecutive dup+binop pairs that flag a
/// body (measurement threshold).
pub const DUP_BINOP_RUN: usize = 3;

fn is_const_push(code: i32) -> bool {
    matches!(
        code,
        op::PushNull
            | op::PushUndefined
            | op::PushConstant
            | op::PushByte
            | op::PushShort
            | op::PushTrue
            | op::PushFalse
            | op::PushNan
            | op::PushString
            | op::PushInt
            | op::PushUInt
            | op::PushDouble
            | op::PushDecimal
            | op::PushDNan
    )
}

fn is_binop(code: i32) -> bool {
    matches!(
        code,
        op::Add
            | op::Subtract
            | op::Multiply
            | op::Divide
            | op::Modulo
            | op::LShift
            | op::RShift
            | op::URShift
            | op::BitAnd
            | op::BitOr
            | op::BitXor
            | op::Equals
            | op::StrictEquals
            | op::LessThan
            | op::LessEquals
            | op::GreaterThan
            | op::GreaterEquals
            | op::InstanceOf
            | op::IsType
            | op::IsTypeLate
            | op::In
            | op::AddP
            | op::SubtractP
            | op::MultiplyP
            | op::DivideP
            | op::ModuloP
            | op::AddI
            | op::SubtractI
            | op::MultiplyI
            | op::Concat
            | op::AddD
    )
}

fn is_arith_binop(code: i32) -> bool {
    matches!(
        code,
        op::Add
            | op::Subtract
            | op::Multiply
            | op::Divide
            | op::Modulo
            | op::LShift
            | op::RShift
            | op::URShift
            | op::BitAnd
            | op::BitOr
            | op::BitXor
            | op::AddP
            | op::SubtractP
            | op::MultiplyP
            | op::DivideP
            | op::ModuloP
            | op::AddI
            | op::SubtractI
            | op::MultiplyI
    )
}

fn is_cond_branch(code: i32) -> bool {
    matches!(
        code,
        op::IfNLt
            | op::IfNLe
            | op::IfNGt
            | op::IfNGe
            | op::IfTrue
            | op::IfFalse
            | op::IfEq
            | op::IfNe
            | op::IfLt
            | op::IfLe
            | op::IfGt
            | op::IfGe
            | op::IfStrictEq
            | op::IfStrictNe
    )
}

fn is_uncond_transfer(code: i32) -> bool {
    matches!(
        code,
        op::Jump | op::LookupSwitch | op::ReturnVoid | op::ReturnValue | op::Throw
    )
}

/// Pseudo-instructions skipped when judging an
/// unreachable run head (`label` + debug family).
fn is_transparent(code: i32) -> bool {
    matches!(
        code,
        op::Label | op::Debug | op::DebugLine | op::DebugFile | op::BkptLine | op::Timestamp
    )
}

/// Scans one decoded body (addresses already marked)
/// for the four patterns; each count is 0 or 1.
#[must_use]
pub fn scan_obfuscation_patterns(code: &[Avm2Instruction]) -> ObfuscationCounts {
    let codes: Vec<i32> = code.iter().map(|ins| ins.definition.code).collect();
    let mut flags = ObfuscationCounts::default();

    // dup+binop runs.
    let mut run = 0_usize;
    let mut i = 0_usize;
    while i + 1 < codes.len() {
        if codes[i] == op::Dup && is_binop(codes[i + 1]) {
            run += 1;
            if run >= DUP_BINOP_RUN {
                flags.dupbinop = 1;
            }
            i += 2;
        } else {
            run = 0;
            i += 1;
        }
    }

    // Jump targets (Java getTargetAddress:
    // address + 4 + operand 0).
    let mut targets: HashSet<i64> = HashSet::new();
    for ins in code {
        let c = ins.definition.code;
        if c == op::Jump || is_cond_branch(c) {
            targets.insert(ins.get_target_address());
        }
    }

    for (idx, ins) in code.iter().enumerate() {
        let c = ins.definition.code;
        // Junk fall-through jumps.
        if (c == op::Jump || is_cond_branch(c))
            && let Some(next) = code.get(idx + 1)
            && ins.get_target_address() == next.get_address()
        {
            flags.junkjump = 1;
        }
        // Unreachable run head after a transfer
        // (transparent pseudo-ops do not end the run).
        if is_uncond_transfer(c) {
            let mut j = idx + 1;
            while let Some(candidate) = code.get(j) {
                let cc = candidate.definition.code;
                if is_transparent(cc) {
                    j += 1;
                    continue;
                }
                if !targets.contains(&candidate.get_address()) {
                    flags.junkjump = 1;
                }
                break;
            }
        }
        // Constant-fed conditional branch.
        if is_cond_branch(c) && idx > 0 && is_const_push(codes[idx - 1]) {
            flags.constcond = 1;
        }
        // Simplify proxy: const, const, arith-binop.
        if is_arith_binop(c)
            && idx >= 2
            && is_const_push(codes[idx - 2])
            && is_const_push(codes[idx - 1])
        {
            flags.simplify_diff = 1;
        }
    }
    flags
}

/// Scans every ABC block's bodies, summing per-body
/// flags into per-file body counts. A block that
/// fails to decode (or panics while scanning)
/// contributes zeros.
#[must_use]
pub fn scan_blocks(blocks: &[Vec<u8>]) -> ObfuscationCounts {
    let mut total = ObfuscationCounts::default();
    for block in blocks {
        let scanned = catch_unwind(AssertUnwindSafe(|| {
            let mut counts = ObfuscationCounts::default();
            if let Ok(abc) = ash_abc_core::structured::decode_abc(block) {
                for body in &abc.bodies {
                    let flags = catch_unwind(AssertUnwindSafe(|| {
                        let mut code = Avm2Code::from_code_bytes(&body.code, Some(body));
                        code.mark_offsets();
                        scan_obfuscation_patterns(&code.code)
                    }));
                    if let Ok(flags) = flags {
                        counts.dupbinop += flags.dupbinop;
                        counts.junkjump += flags.junkjump;
                        counts.constcond += flags.constcond;
                        counts.simplify_diff += flags.simplify_diff;
                    }
                }
            }
            counts
        }));
        if let Ok(counts) = scanned {
            total.dupbinop += counts.dupbinop;
            total.junkjump += counts.junkjump;
            total.constcond += counts.constcond;
            total.simplify_diff += counts.simplify_diff;
        }
    }
    total
}
