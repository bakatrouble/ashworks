//! Shared rewrite engine for stage 3 passes: instruction removal
//! with full branch/switch/exception remapping, and IR rebuild
//! (blocks, frames, validation) for transformed instruction streams.

use crate::constant_pool::ConstantPool;

use super::analysis::{analyze_frames, validate};
use super::cfg::{build_blocks, reachable_instrs};
use super::ir::{CodePos, IrError, IrException, IrInstr, IrMethod, TargetRef};

/// Rebuild blocks/frames for a transformed instruction stream and
/// validate the result. Frame failure is an `Err` (the caller treats
/// it as "pass produced nothing usable" and falls back).
pub(crate) fn rebuild(
    pool: &ConstantPool,
    base: &IrMethod,
    instrs: Vec<IrInstr>,
    exceptions: Vec<IrException>,
) -> Result<IrMethod, IrError> {
    let reachable = reachable_instrs(&instrs, &exceptions);
    let frames = analyze_frames(pool, &instrs, &exceptions, base.scope_depth)?;
    let mut blocks = build_blocks(&instrs, &exceptions, &reachable);
    for blk in &mut blocks {
        blk.frame.entry = frames.entries.get(blk.start as usize).copied().flatten();
        let (mut peak_stack, mut peak_scope) = (0u32, 0u32);
        for framed in frames
            .entries
            .iter()
            .skip(blk.start as usize)
            .take((blk.end - blk.start) as usize)
            .flatten()
        {
            peak_stack = peak_stack.max(framed.stack_depth);
            peak_scope = peak_scope.max(framed.scope_depth);
        }
        blk.frame.peak_stack = peak_stack;
        blk.frame.peak_scope = peak_scope;
    }
    let ir = IrMethod {
        method: base.method,
        minor: base.minor,
        instrs,
        blocks,
        exceptions,
        scope_depth: base.scope_depth,
        local_floor: base.local_floor,
        declared_max_stack: base.declared_max_stack,
        declared_max_locals: base.declared_max_locals,
        declared_max_scope: base.declared_max_scope,
        instr_frames: frames.entries,
        peaks: frames.peaks,
    };
    validate(&ir)?;
    Ok(ir)
}

pub(crate) enum Removal {
    Removed(IrMethod, u32),
    Skipped(&'static str),
}

/// Per-instruction covering-exception index lists, in instruction
/// order. Passes that delete reachable instructions require identical
/// coverage across the deleted span (see `pure_pop`, `const_fold`).
pub(crate) fn covering_exceptions(ir: &IrMethod) -> Vec<Vec<u32>> {
    let len = ir.instrs.len();
    (0..len)
        .map(|idx| {
            ir.exceptions
                .iter()
                .enumerate()
                .filter_map(|(ei, e)| {
                    let from = e.from.index(len);
                    let to = e.to.index(len);
                    let idx = u32::try_from(idx).unwrap_or(u32::MAX);
                    (from <= idx && idx < to).then(|| u32::try_from(ei).unwrap_or(u32::MAX))
                })
                .collect()
        })
        .collect()
}

fn map_target(
    t: TargetRef,
    old_to_new: &[Option<u32>],
    kept: &[u32],
) -> Result<TargetRef, &'static str> {
    let Some(i) = t.instr_index() else {
        // EndOfCode / BeyondCode are preserved verbatim (only legal
        // unreachable; the emitter/verifier judge them downstream).
        return Ok(t);
    };
    if let Some(&Some(new)) = old_to_new.get(i as usize) {
        return Ok(TargetRef::Instr(new));
    }
    // Removed target (nop / jump-to-next): the next surviving
    // instruction is the semantic continuation.
    let pos = kept.partition_point(|&k| k <= i);
    match kept.get(pos) {
        Some(&next_old) => Ok(TargetRef::Instr(
            old_to_new[next_old as usize].ok_or("target maps past body end")?,
        )),
        None => Err("branch target removed with no following instruction"),
    }
}

fn map_pos(pos: CodePos, old_to_new: &[Option<u32>], kept: &[u32]) -> CodePos {
    match pos {
        CodePos::EndOfCode => CodePos::EndOfCode,
        CodePos::Instr(i) => {
            if let Some(&Some(new)) = old_to_new.get(i as usize) {
                return CodePos::Instr(new);
            }
            let at = kept.partition_point(|&k| k < i);
            match kept.get(at) {
                Some(&next_old) => old_to_new
                    .get(next_old as usize)
                    .copied()
                    .flatten()
                    .map_or(CodePos::EndOfCode, CodePos::Instr),
                None => CodePos::EndOfCode,
            }
        }
    }
}

/// Remove instructions (by index) with full target/position remapping.
/// Skips (no change) when removal would empty an exception range, move
/// a handler to code end, strand a branch target past the last
/// surviving instruction, or empty the body. Exception entries are
/// never dropped or reordered, so `newcatch` indices stay valid.
pub(crate) fn remove_instructions(
    pool: &ConstantPool,
    ir: &IrMethod,
    remove: &[bool],
) -> Result<Removal, IrError> {
    validate(ir)?;
    let mut kept: Vec<u32> = Vec::new();
    let mut old_to_new: Vec<Option<u32>> = vec![None; ir.instrs.len()];
    let mut removed: u32 = 0;
    for (i, slot) in old_to_new.iter_mut().enumerate() {
        if remove.get(i).copied().unwrap_or(false) {
            removed = removed.saturating_add(1);
        } else {
            *slot = Some(u32::try_from(kept.len()).unwrap_or(u32::MAX));
            kept.push(u32::try_from(i).unwrap_or(u32::MAX));
        }
    }
    if removed == 0 {
        return Ok(Removal::Skipped("nothing to remove"));
    }
    if kept.is_empty() {
        return Ok(Removal::Skipped("removal would empty the body"));
    }
    let new_len = kept.len();
    let mut instrs: Vec<IrInstr> = Vec::with_capacity(new_len);
    for &old in &kept {
        let mut ins = ir.instrs[old as usize].clone();
        if let Some(b) = ins.branch {
            match map_target(b, &old_to_new, &kept) {
                Ok(t) => ins.branch = Some(t),
                Err(r) => return Ok(Removal::Skipped(r)),
            }
        }
        if let Some(sw) = &mut ins.switch {
            sw.default = match map_target(sw.default, &old_to_new, &kept) {
                Ok(t) => t,
                Err(r) => return Ok(Removal::Skipped(r)),
            };
            for case in &mut sw.cases {
                *case = match map_target(*case, &old_to_new, &kept) {
                    Ok(t) => t,
                    Err(r) => return Ok(Removal::Skipped(r)),
                };
            }
        }
        instrs.push(ins);
    }
    let mut exceptions: Vec<IrException> = Vec::with_capacity(ir.exceptions.len());
    for e in &ir.exceptions {
        let mapped = IrException {
            from: map_pos(e.from, &old_to_new, &kept),
            to: map_pos(e.to, &old_to_new, &kept),
            target: map_pos(e.target, &old_to_new, &kept),
            type_name: e.type_name,
            name: e.name,
        };
        let from = mapped.from.index(new_len);
        let to = mapped.to.index(new_len);
        if mapped.from == CodePos::EndOfCode || mapped.target == CodePos::EndOfCode || from >= to {
            return Ok(Removal::Skipped(
                "removal would empty an exception range or strand its handler",
            ));
        }
        exceptions.push(mapped);
    }
    Ok(Removal::Removed(
        rebuild(pool, ir, instrs, exceptions)?,
        removed,
    ))
}
