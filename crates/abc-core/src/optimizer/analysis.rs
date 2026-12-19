//! Frame analysis (operand-stack / scope depths, verifier-identical
//! min-merge worklist) and IR invariant validation.

use std::collections::VecDeque;

use crate::constant_pool::ConstantPool;
use crate::verify::stack::{effect, scope_delta};
use crate::verify::tables::{Flow, Form, spec};

use super::cfg::instr_successors;
use super::ir::{
    CodePos, EdgeKind, FrameState, IrError, IrException, IrInstr, IrMethod, TargetRef,
};

/// Peak depths over reachable code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameFacts {
    pub peak_stack: u32,
    pub peak_scope: u32,
}

/// Result of [`analyze_frames`]: per-instruction entries plus peaks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameAnalysis {
    pub entries: Vec<Option<FrameState>>,
    pub peaks: FrameFacts,
}

fn frame_err(pc: usize, op: u8, what: &str, needed: u32, have: u32) -> IrError {
    IrError::Frame(format!(
        "{what} at pc {pc}: opcode 0x{op:02x} needs {needed}, have {have}"
    ))
}

/// Run the verifier's depth analysis over IR instructions: entry
/// depths `(0, scope_depth)`, exception handlers seeded `(1,
/// scope_depth)`, joins min-merge. No overflow checks (emission
/// recomputes the headers from the peaks, so overflow against the
/// emitted header is impossible for reachable code).
#[expect(
    clippy::too_many_lines,
    reason = "one worklist mirrors the verifier's stack run (verify/stack.rs)"
)]
pub fn analyze_frames(
    pool: &ConstantPool,
    instrs: &[IrInstr],
    exceptions: &[IrException],
    scope_depth: u32,
) -> Result<FrameAnalysis, IrError> {
    let count = instrs.len();
    if count == 0 {
        return Err(IrError::EmptyBody);
    }
    let mut entries: Vec<Option<FrameState>> = vec![None; count];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mark = |entries: &mut Vec<Option<FrameState>>,
                q: &mut VecDeque<usize>,
                i: usize,
                s: FrameState| {
        if entries.get(i).is_some_and(Option::is_none) {
            entries[i] = Some(s);
            q.push_back(i);
        }
    };
    mark(
        &mut entries,
        &mut queue,
        0,
        FrameState {
            stack_depth: 0,
            scope_depth,
        },
    );
    for e in exceptions {
        if let Some(hi) = e.handler_instr() {
            mark(
                &mut entries,
                &mut queue,
                hi as usize,
                FrameState {
                    stack_depth: 1,
                    scope_depth,
                },
            );
        }
    }
    let mut peaks = FrameFacts {
        peak_stack: 0,
        peak_scope: scope_depth,
    };
    let count_u32 = u32::try_from(count).unwrap_or(u32::MAX);
    while let Some(i) = queue.pop_front() {
        let Some(entry) = entries[i] else { continue };
        let ins = &instrs[i];
        let (pops, pushes) = effect(pool, ins.op, ins.a(), ins.b());
        if entry.stack_depth < pops {
            return Err(frame_err(
                ins.orig_pc,
                ins.op,
                "stack underflow",
                pops,
                entry.stack_depth,
            ));
        }
        let out_depth = entry.stack_depth - pops + pushes;
        peak_scope_check(&mut peaks, entry.scope_depth);
        let out_scope = match scope_delta(ins.op) {
            1 => entry.scope_depth.saturating_add(1),
            -1 => {
                if entry.scope_depth <= scope_depth {
                    return Err(IrError::Frame(format!(
                        "scope underflow at pc {}: opcode 0x{:02x} pops below initial scope depth",
                        ins.orig_pc, ins.op
                    )));
                }
                entry.scope_depth - 1
            }
            _ => entry.scope_depth,
        };
        peaks.peak_stack = peaks.peak_stack.max(entry.stack_depth).max(out_depth);
        // (scope peak tracked below)
        peaks.peak_scope = peaks.peak_scope.max(entry.scope_depth).max(out_scope);
        let out = FrameState {
            stack_depth: out_depth,
            scope_depth: out_scope,
        };
        for j in instr_successors(ins, u32::try_from(i).unwrap_or(u32::MAX), count_u32) {
            let ju = j as usize;
            if ju >= count {
                return Err(IrError::Frame(format!(
                    "control falls off end of body after pc {}",
                    ins.orig_pc
                )));
            }
            match entries[ju] {
                None => {
                    entries[ju] = Some(out);
                    queue.push_back(ju);
                }
                Some(prev) => {
                    let merged = FrameState {
                        stack_depth: prev.stack_depth.min(out.stack_depth),
                        scope_depth: prev.scope_depth.min(out.scope_depth),
                    };
                    if merged != prev {
                        entries[ju] = Some(merged);
                        queue.push_back(ju);
                    }
                }
            }
        }
    }
    Ok(FrameAnalysis { entries, peaks })
}

fn peak_scope_check(peaks: &mut FrameFacts, scope: u32) {
    peaks.peak_scope = peaks.peak_scope.max(scope);
}

/// Expected operand count for `op` at `minor`.
fn operand_arity(minor: u16, ins: &IrInstr) -> Result<usize, IrError> {
    let Some(sp) = spec(ins.op) else {
        return Err(IrError::InvalidIr(format!(
            "opcode 0x{:02x} at pc {} not in verifier table",
            ins.op, ins.orig_pc
        )));
    };
    let _ = minor;
    if sp.form == Form::Debug && ins.debug.is_none() {
        return Err(IrError::InvalidIr(format!(
            "debug at pc {} missing operands",
            ins.orig_pc
        )));
    }
    // Branch/switch offsets live in `branch`/`switch`, not `operands`.
    Ok(match sp.form {
        Form::U8 | Form::U30 => 1,
        Form::U30x2 => 2,
        Form::None | Form::S24 | Form::LookupSwitch | Form::Debug => 0,
    })
}

/// Validate IR invariants. Purely structural (pool bounds belong to
/// the verifier): block partition, operand arity vs. the verifier
/// table, target/block consistency, switch case order, exception
/// ranges, and `u8` operand ranges.
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single invariant sweep: partition, arity, successors, exceptions (see optimizer-ir.md)"
)]
pub fn validate(ir: &IrMethod) -> Result<(), IrError> {
    let bad = |m: String| IrError::InvalidIr(m);
    if ir.instrs.is_empty() {
        return Err(IrError::EmptyBody);
    }
    let count = ir.instrs.len();
    let count_u32 = u32::try_from(count).map_err(|_| bad("too many instructions".into()))?;
    // Blocks partition the instruction stream.
    let mut expect_start = 0u32;
    for (bi, blk) in ir.blocks.iter().enumerate() {
        if blk.start != expect_start || blk.end <= blk.start || blk.end > count_u32 {
            return Err(bad(format!(
                "block {bi} range {}..{} breaks partition at {expect_start}",
                blk.start, blk.end
            )));
        }
        expect_start = blk.end;
    }
    if expect_start != count_u32 {
        return Err(bad(format!(
            "blocks end at {expect_start}, instrs end at {count_u32}"
        )));
    }
    for (i, ins) in ir.instrs.iter().enumerate() {
        let idx = u32::try_from(i).unwrap_or(u32::MAX);
        let arity = operand_arity(ir.minor, ins)?;
        let form = spec(ins.op).map_or(Form::None, |s| s.form);
        let want_branch = form == Form::S24;
        let want_switch = form == Form::LookupSwitch;
        if ins.operands.len() != arity {
            return Err(bad(format!(
                "instruction {idx} opcode 0x{:02x} has {} operands, want {arity}",
                ins.op,
                ins.operands.len()
            )));
        }
        if want_branch != ins.branch.is_some() || want_switch != ins.switch.is_some() {
            return Err(bad(format!(
                "instruction {idx} branch/switch shape mismatch for opcode 0x{:02x}",
                ins.op
            )));
        }
        if form == Form::U8 && ins.a() > 0xff {
            return Err(bad(format!(
                "instruction {idx} u8 operand {} exceeds 255",
                ins.a()
            )));
        }
        if let Some(sw) = &ins.switch {
            for t in std::iter::once(sw.default).chain(sw.cases.iter().copied()) {
                let Some(ti) = t.instr_index() else {
                    return Err(bad(format!(
                        "instruction {idx} switch target is not an instruction"
                    )));
                };
                if ti >= count_u32 {
                    return Err(bad(format!(
                        "instruction {idx} switch target {ti} out of range"
                    )));
                }
            }
            // Case displacements must be non-decreasing; in IR
            // coordinates that is case instruction order (the
            // default displacement is not part of the case order).
            let mut prev_case: Option<u32> = None;
            for &c in &sw.cases {
                let ti = c.instr_index().unwrap_or(u32::MAX);
                if let Some(p) = prev_case
                    && ti < p
                {
                    return Err(bad(format!("instruction {idx} switch cases unsorted")));
                }
                prev_case = Some(ti);
            }
        }
        if let Some(b) = ins.branch
            && let Some(ti) = b.instr_index()
            && ti >= count_u32
        {
            return Err(bad(format!(
                "instruction {idx} branch target {ti} out of range"
            )));
        }
    }
    // Block successors must match the flow of each block's last
    // instruction, and every branch target must start a block.
    for (bi, blk) in ir.blocks.iter().enumerate() {
        let last = &ir.instrs[(blk.end - 1) as usize];
        let flow = spec(last.op).map_or(Flow::Fall, |s| s.flow);
        let block_of_target = |t: TargetRef| -> Option<u32> {
            let ti = t.instr_index()?;
            ir.blocks
                .iter()
                .position(|b| b.start == ti)
                .map(|p| u32::try_from(p).unwrap_or(u32::MAX))
        };
        let mut want: Vec<(u32, EdgeKind)> = Vec::new();
        let next = u32::try_from(bi + 1).unwrap_or(u32::MAX);
        let has_next = (blk.end as usize) < count;
        match flow {
            Flow::Fall | Flow::Cond => {
                if flow == Flow::Cond
                    && let Some(b) = last.branch
                    && let Some(tb) = block_of_target(b)
                {
                    want.push((tb, EdgeKind::Branch));
                }
                if has_next {
                    want.push((next, EdgeKind::Fallthrough));
                }
            }
            Flow::Jump => {
                if let Some(b) = last.branch
                    && let Some(tb) = block_of_target(b)
                {
                    want.push((tb, EdgeKind::Branch));
                }
            }
            Flow::Switch => {
                if let Some(sw) = &last.switch {
                    if let Some(tb) = block_of_target(sw.default) {
                        want.push((tb, EdgeKind::SwitchDefault));
                    }
                    for (ci, &c) in sw.cases.iter().enumerate() {
                        if let Some(tb) = block_of_target(c) {
                            want.push((
                                tb,
                                EdgeKind::SwitchCase(u32::try_from(ci).unwrap_or(u32::MAX)),
                            ));
                        }
                    }
                }
            }
            Flow::Return | Flow::Throw => {}
        }
        let got: Vec<(u32, EdgeKind)> = blk
            .successors
            .iter()
            .map(|e| (e.to_block, e.kind))
            .collect();
        if got != want {
            return Err(bad(format!("block {bi} successors {got:?}, want {want:?}")));
        }
        for (tb, _) in &want {
            if *tb as usize >= ir.blocks.len() {
                return Err(bad(format!("block {bi} successor block {tb} out of range")));
            }
        }
    }
    // Exception ranges.
    for (i, e) in ir.exceptions.iter().enumerate() {
        let from = e.from.index(count);
        let to = e.to.index(count);
        if from == count_u32 {
            return Err(IrError::InvalidException {
                index: i,
                reason: "from is code end",
            });
        }
        if from >= to || to > count_u32 {
            return Err(IrError::InvalidException {
                index: i,
                reason: "range empty or past end",
            });
        }
        if e.handler_instr().is_none() {
            return Err(IrError::InvalidException {
                index: i,
                reason: "handler target is code end",
            });
        }
        let hi = e.handler_instr().unwrap_or(u32::MAX);
        if hi >= count_u32 {
            return Err(IrError::InvalidException {
                index: i,
                reason: "handler target out of range",
            });
        }
        if ir.blocks.iter().all(|b| b.start != hi) {
            return Err(bad(format!(
                "exception {i} handler {hi} does not start a block"
            )));
        }
        let _ = CodePos::Instr(0);
    }
    Ok(())
}
