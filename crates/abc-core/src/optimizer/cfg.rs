//! CFG construction for the optimizer IR: instruction successors,
//! reachability, and basic-block partition.

use std::collections::{HashSet, VecDeque};

use crate::verify::tables::{Flow, spec};

use super::ir::{BasicBlock, BlockFrame, CodePos, Edge, EdgeKind, IrException, IrInstr, TargetRef};

/// Instruction successors (indices) by flow shape. `EndOfCode` /
/// `BeyondCode` targets produce no successor here; reachability and
/// validation judge them separately.
pub(crate) fn instr_successors(ins: &IrInstr, idx: u32, count: u32) -> Vec<u32> {
    let flow = spec(ins.op).map_or(Flow::Fall, |s| s.flow);
    let mut out = Vec::new();
    let push_target = |t: Option<TargetRef>, out: &mut Vec<u32>| {
        if let Some(TargetRef::Instr(i)) = t
            && i < count
        {
            out.push(i);
        }
    };
    match flow {
        Flow::Jump => push_target(ins.branch, &mut out),
        Flow::Cond => {
            push_target(ins.branch, &mut out);
            out.push(idx + 1);
        }
        Flow::Switch => {
            if let Some(sw) = &ins.switch {
                push_target(Some(sw.default), &mut out);
                for &c in &sw.cases {
                    push_target(Some(c), &mut out);
                }
            }
        }
        Flow::Fall => out.push(idx + 1),
        Flow::Return | Flow::Throw => {}
    }
    out
}

pub(crate) fn reachable_instrs(instrs: &[IrInstr], exceptions: &[IrException]) -> Vec<bool> {
    let count = instrs.len();
    let mut seen = vec![false; count];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mark = |i: usize, seen: &mut Vec<bool>, q: &mut VecDeque<usize>| {
        if i < count && !seen[i] {
            seen[i] = true;
            q.push_back(i);
        }
    };
    if count > 0 {
        mark(0, &mut seen, &mut queue);
    }
    for e in exceptions {
        if let Some(i) = e.handler_instr() {
            mark(i as usize, &mut seen, &mut queue);
        }
    }
    while let Some(i) = queue.pop_front() {
        let idx = u32::try_from(i).unwrap_or(u32::MAX);
        for j in instr_successors(&instrs[i], idx, u32::try_from(count).unwrap_or(u32::MAX)) {
            mark(j as usize, &mut seen, &mut queue);
        }
    }
    seen
}

#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "leader collection plus per-flow successor wiring in one partition pass"
)]
pub(crate) fn build_blocks(
    instrs: &[IrInstr],
    exceptions: &[IrException],
    reachable: &[bool],
) -> Vec<BasicBlock> {
    let count = instrs.len();
    let mut leaders: HashSet<u32> = HashSet::new();
    leaders.insert(0);
    for (i, ins) in instrs.iter().enumerate() {
        let idx = u32::try_from(i).unwrap_or(u32::MAX);
        let flow = spec(ins.op).map_or(Flow::Fall, |s| s.flow);
        let mut targets: Vec<TargetRef> = Vec::new();
        if let Some(b) = ins.branch {
            targets.push(b);
        }
        if let Some(sw) = &ins.switch {
            targets.push(sw.default);
            targets.extend(sw.cases.iter().copied());
        }
        for t in targets {
            if let Some(ti) = t.instr_index() {
                leaders.insert(ti);
            }
        }
        if flow != Flow::Fall && idx + 1 < u32::try_from(count).unwrap_or(u32::MAX) {
            leaders.insert(idx + 1);
        }
    }
    for e in exceptions {
        for p in [e.from, e.to] {
            if let CodePos::Instr(i) = p {
                leaders.insert(i);
            }
        }
        if let Some(i) = e.handler_instr() {
            leaders.insert(i);
        }
    }
    let mut starts: Vec<u32> = leaders.into_iter().collect();
    starts.sort_unstable();
    starts.dedup();
    let mut blocks = Vec::with_capacity(starts.len());
    for (bi, &start) in starts.iter().enumerate() {
        let end = starts
            .get(bi + 1)
            .copied()
            .unwrap_or(u32::try_from(count).unwrap_or(u32::MAX));
        let mut successors = Vec::new();
        let last_idx = end.saturating_sub(1);
        if let Some(last) = instrs.get(last_idx as usize) {
            let flow = spec(last.op).map_or(Flow::Fall, |s| s.flow);
            let next_block = u32::try_from(bi + 1).unwrap_or(u32::MAX);
            let to_block = |t: TargetRef, blocks_starts: &[u32]| -> Option<u32> {
                let ti = t.instr_index()?;
                blocks_starts
                    .iter()
                    .position(|&s| s == ti)
                    .map(|p| u32::try_from(p).unwrap_or(u32::MAX))
            };
            match flow {
                Flow::Fall => {
                    if next_block < u32::try_from(starts.len()).unwrap_or(u32::MAX)
                        && (end as usize) < count
                    {
                        successors.push(Edge {
                            to_block: next_block,
                            kind: EdgeKind::Fallthrough,
                        });
                    }
                }
                Flow::Jump => {
                    if let Some(b) = last.branch
                        && let Some(tb) = to_block(b, &starts)
                    {
                        successors.push(Edge {
                            to_block: tb,
                            kind: EdgeKind::Branch,
                        });
                    }
                }
                Flow::Cond => {
                    if let Some(b) = last.branch
                        && let Some(tb) = to_block(b, &starts)
                    {
                        successors.push(Edge {
                            to_block: tb,
                            kind: EdgeKind::Branch,
                        });
                    }
                    if next_block < u32::try_from(starts.len()).unwrap_or(u32::MAX)
                        && (end as usize) < count
                    {
                        successors.push(Edge {
                            to_block: next_block,
                            kind: EdgeKind::Fallthrough,
                        });
                    }
                }
                Flow::Switch => {
                    if let Some(sw) = &last.switch {
                        if let Some(tb) = to_block(sw.default, &starts) {
                            successors.push(Edge {
                                to_block: tb,
                                kind: EdgeKind::SwitchDefault,
                            });
                        }
                        for (ci, &c) in sw.cases.iter().enumerate() {
                            if let Some(tb) = to_block(c, &starts) {
                                successors.push(Edge {
                                    to_block: tb,
                                    kind: EdgeKind::SwitchCase(
                                        u32::try_from(ci).unwrap_or(u32::MAX),
                                    ),
                                });
                            }
                        }
                    }
                }
                Flow::Return | Flow::Throw => {}
            }
        }
        let covering: Vec<u32> = exceptions
            .iter()
            .enumerate()
            .filter_map(|(ei, e)| {
                let from = e.from.index(count);
                let to = e.to.index(count);
                (from < end && start < to).then(|| u32::try_from(ei).unwrap_or(u32::MAX))
            })
            .collect();
        blocks.push(BasicBlock {
            start,
            end,
            successors,
            reachable: reachable.get(start as usize).copied().unwrap_or(false),
            frame: BlockFrame::default(),
            covering_exceptions: covering,
        });
    }
    blocks
}
