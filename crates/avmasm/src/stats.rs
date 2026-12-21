//! Per-instruction stack/scope statistics for the disassembly
//! suffix (`<index>:<stackpos><±delta>,<scopepos>`), computed
//! by a control-flow walk over the decoded body: entry at
//! instruction 0 with stack 0 and scope = `init_scope_depth`,
//! successors are fallthrough plus branch/switch targets,
//! exception handlers are seeded afterwards (stack 1, scope
//! carried from the end of the protected range). Instructions
//! the walk never reaches keep `(0, 0)`.
//!
//! Merge points keep the first-visit state (fallthrough-first
//! depth-first). The reference walk assigns merge states by a
//! different traversal, so on a small minority of complex CFGs
//! (roughly 1-2% of bodies in the blessed corpus) stack
//! positions after a merge can differ from the reference
//! `CodeStats` listing; straight-line and single-branch bodies
//! match exactly.
//!
//! The stack-delta table follows the AVM2 instruction
//! semantics as the reference decompiler's `CodeStats` walk
//! measures them — including its quirks: locals read/write are
//! stack-neutral here, `pushscope`/`pushwith` count −1 on the
//! stack while growing the scope stack, and `popscope` is
//! stack-neutral while shrinking it. Call-family deltas are
//! formulas over the argument count operand.

use crate::avm2::Insn;
use std::collections::{HashMap, HashSet};
use swf::avm2::types::{MethodBody, Op};

/// Statistics recorded for one instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct InsnStats {
    /// Stack position before the instruction.
    pub stack_pos: i32,
    /// Scope position before the instruction.
    pub scope_pos: i32,
    /// Stack delta of the instruction.
    pub delta: i32,
}

fn argc_delta(op: &Op) -> Option<i32> {
    let n = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
    let delta = match op {
        // pops callable/object + args, pushes result
        Op::Call { num_args }
        | Op::ConstructSuper { num_args }
        | Op::CallPropVoid { num_args, .. }
        | Op::CallSuperVoid { num_args, .. } => -n(*num_args) - 1,
        Op::CallMethod { num_args, .. }
        | Op::CallProperty { num_args, .. }
        | Op::CallSuper { num_args, .. }
        | Op::Construct { num_args }
        | Op::ConstructProp { num_args, .. } => -n(*num_args),
        // pops args, pushes result/array
        Op::CallPropLex { num_args, .. }
        | Op::CallStatic { num_args, .. }
        | Op::NewArray { num_args } => 1 - n(*num_args),
        // pops name/value pairs, pushes object
        Op::NewObject { num_args } => 1 - 2 * n(*num_args),
        // pops type list + base type, pushes specialized type
        Op::ApplyType { num_types } => -n(*num_types),
        _ => return None,
    };
    Some(delta)
}

/// Whether a multiname operand pops its (computed) name from
/// the stack: the `…L` kinds carry no static name, so property
/// operations on them consume one extra stack value.
fn multiname_is_dynamic(pool: &swf::avm2::types::ConstantPool, wire: u32) -> bool {
    let Some(mn) = usize::try_from(wire)
        .ok()
        .filter(|&i| i > 0)
        .and_then(|i| pool.multinames.get(i - 1))
    else {
        return false;
    };
    matches!(
        mn,
        swf::avm2::types::Multiname::MultinameL { .. }
            | swf::avm2::types::Multiname::MultinameLA { .. }
            | swf::avm2::types::Multiname::RTQName { .. }
            | swf::avm2::types::Multiname::RTQNameA { .. }
            | swf::avm2::types::Multiname::RTQNameL
            | swf::avm2::types::Multiname::RTQNameLA
    )
}

fn dynamic_name_adjust(pool: &swf::avm2::types::ConstantPool, op: &Op) -> i32 {
    let wire = match op {
        Op::GetProperty { index }
        | Op::SetProperty { index }
        | Op::InitProperty { index }
        | Op::GetSuper { index }
        | Op::SetSuper { index }
        | Op::GetDescendants { index }
        | Op::FindProperty { index }
        | Op::FindPropStrict { index }
        | Op::FindDef { index }
        | Op::GetLex { index }
        | Op::CallProperty { index, .. }
        | Op::CallPropVoid { index, .. }
        | Op::CallPropLex { index, .. }
        | Op::CallSuper { index, .. }
        | Op::CallSuperVoid { index, .. }
        | Op::ConstructProp { index, .. } => index.as_u30(),
        _ => return 0,
    };
    if multiname_is_dynamic(pool, wire) {
        -1
    } else {
        0
    }
}

/// Stack delta of one decoded instruction (`None` op = 0).
#[must_use]
pub(crate) fn stack_delta(pool: &swf::avm2::types::ConstantPool, op: Option<&Op>) -> i32 {
    let Some(op) = op else { return 0 };
    let adjust = dynamic_name_adjust(pool, op);
    if let Some(delta) = argc_delta(op) {
        return delta + adjust;
    }
    (match op {
        // pushes one value
        Op::PushByte { .. }
        | Op::PushShort { .. }
        | Op::PushString { .. }
        | Op::PushInt { .. }
        | Op::PushUint { .. }
        | Op::PushDouble { .. }
        | Op::PushNamespace { .. }
        | Op::PushNaN
        | Op::PushNull
        | Op::PushTrue
        | Op::PushFalse
        | Op::PushUndefined
        | Op::Dup
        | Op::FindDef { .. }
        | Op::FindProperty { .. }
        | Op::FindPropStrict { .. }
        | Op::GetLex { .. }
        | Op::GetScopeObject { .. }
        | Op::GetGlobalScope
        | Op::HasNext2 { .. }
        | Op::NewActivation
        | Op::NewCatch { .. }
        | Op::NewFunction { .. } => 1,
        // pops two, pushes one
        Op::Add
        | Op::Subtract
        | Op::Multiply
        | Op::Divide
        | Op::Modulo
        | Op::BitAnd
        | Op::BitOr
        | Op::BitXor
        | Op::LShift
        | Op::RShift
        | Op::URShift
        | Op::Equals
        | Op::StrictEquals
        | Op::GreaterThan
        | Op::GreaterEquals
        | Op::LessThan
        | Op::LessEquals
        | Op::In
        | Op::AsTypeLate
        | Op::IsTypeLate
        | Op::DeleteProperty { .. }
        | Op::NextName
        | Op::IfFalse { .. }
        | Op::IfTrue { .. }
        | Op::NextValue
        // scope-opening pushes count against the expression
        // stack in the reference walk; plain pops likewise
        | Op::PushScope
        | Op::PushWith
        | Op::Pop
        | Op::ReturnValue
        | Op::Throw
        | Op::LookupSwitch(_) => -1,
        // pops two, pushes nothing (conditionals), or pops two
        // values storing into a slot/property of a third
        Op::SetProperty { .. }
        | Op::InitProperty { .. }
        | Op::SetSlot { .. }
        | Op::SetSuper { .. }
        | Op::IfEq { .. }
        | Op::IfGe { .. }
        | Op::IfGt { .. }
        | Op::IfLe { .. }
        | Op::IfLt { .. }
        | Op::IfNe { .. }
        | Op::IfNge { .. }
        | Op::IfNgt { .. }
        | Op::IfNle { .. }
        | Op::IfNlt { .. }
        | Op::IfStrictEq { .. }
        | Op::IfStrictNe { .. } => -2,
        // everything else is stack-neutral in the reference
        // walk: locals, slots, property reads, conversions,
        // unary ops, debug, jumps, returns, `popscope`, ...
        _ => 0,
    }) + adjust
}

/// Scope delta of one decoded instruction.
#[must_use]
pub(crate) fn scope_delta(op: Option<&Op>) -> i32 {
    match op {
        Some(Op::PushScope | Op::PushWith) => 1,
        Some(Op::PopScope) => -1,
        _ => 0,
    }
}

fn successors(
    op: Option<&Op>,
    idx: usize,
    ins: &Insn,
    pos_of: &HashMap<usize, usize>,
) -> Vec<usize> {
    let fallthrough = idx + 1;
    let target_of = |addr: i64| {
        usize::try_from(addr)
            .ok()
            .and_then(|a| pos_of.get(&a).copied())
    };
    let branch = |offset: i32| -> Option<usize> {
        let base = i64::try_from(ins.addr + ins.width).unwrap_or(i64::MAX);
        target_of(base + i64::from(offset))
    };
    match op {
        Some(Op::Jump { offset }) => branch(*offset).into_iter().collect(),
        Some(
            Op::IfEq { offset }
            | Op::IfFalse { offset }
            | Op::IfGe { offset }
            | Op::IfGt { offset }
            | Op::IfLe { offset }
            | Op::IfLt { offset }
            | Op::IfNe { offset }
            | Op::IfNge { offset }
            | Op::IfNgt { offset }
            | Op::IfNle { offset }
            | Op::IfNlt { offset }
            | Op::IfStrictEq { offset }
            | Op::IfStrictNe { offset }
            | Op::IfTrue { offset },
        ) => {
            let offset = *offset;
            let mut out: Vec<usize> = branch(offset).into_iter().collect();
            out.push(fallthrough);
            out
        }
        Some(Op::LookupSwitch(switch)) => {
            let base = i64::try_from(ins.addr).unwrap_or(i64::MAX);
            let mut out = Vec::new();
            if let Some(t) = target_of(base + i64::from(switch.default_offset)) {
                out.push(t);
            }
            for o in &switch.case_offsets {
                if let Some(t) = target_of(base + i64::from(*o)) {
                    out.push(t);
                }
            }
            out
        }
        Some(Op::ReturnVoid | Op::ReturnValue | Op::Throw) => Vec::new(),
        _ => vec![fallthrough],
    }
}

fn run(
    start: usize,
    mut stack: i32,
    mut scope: i32,
    insns: &[Insn],
    pos_of: &HashMap<usize, usize>,
    pool: &swf::avm2::types::ConstantPool,
    state: &mut [Option<(i32, i32)>],
) {
    let mut work = vec![(start, stack, scope)];
    while let Some((idx, st, sc)) = work.pop() {
        if idx >= insns.len() || state[idx].is_some() {
            continue;
        }
        state[idx] = Some((st, sc));
        let ins = &insns[idx];
        stack = st + stack_delta(pool, ins.op.as_ref());
        scope = sc + scope_delta(ins.op.as_ref());
        for succ in successors(ins.op.as_ref(), idx, ins, pos_of) {
            work.push((succ, stack, scope));
        }
    }
}

/// Walk a decoded body and record per-instruction stats.
/// Unreached instructions keep `(0, 0)` with their table delta.
#[must_use]
pub(crate) fn walk(
    insns: &[Insn],
    body: &MethodBody,
    pool: &swf::avm2::types::ConstantPool,
) -> Vec<InsnStats> {
    let pos_of: HashMap<usize, usize> = insns
        .iter()
        .enumerate()
        .map(|(i, ins)| (ins.addr, i))
        .collect();
    let mut state: Vec<Option<(i32, i32)>> = vec![None; insns.len()];
    let init_scope = i32::try_from(body.init_scope_depth).unwrap_or(0);

    if !insns.is_empty() {
        run(0, 0, init_scope, insns, &pos_of, pool, &mut state);
    }
    // Exception handlers: seeded with stack 1; the scope seed
    // is taken from the end of the protected range, then
    // chained from the highest newly visited instruction.
    let mut handler_scope: Option<i32> = None;
    for e in &body.exceptions {
        let scope_seed = if let Some(s) = handler_scope {
            s
        } else {
            let end_pos = usize::try_from(e.to_offset)
                .ok()
                .and_then(|a| pos_of.get(&a).copied());
            let Some(end_pos) = end_pos else { continue };
            let Some(prev_idx) = end_pos.checked_sub(1) else {
                continue;
            };
            let prev = &insns[prev_idx];
            let (prev_stack, prev_scope) = state[prev_idx].unwrap_or((0, 0));
            let _ = prev_stack;
            prev_scope + scope_delta(prev.op.as_ref())
        };
        let Some(target_idx) = usize::try_from(e.target_offset)
            .ok()
            .and_then(|a| pos_of.get(&a).copied())
        else {
            continue;
        };
        let visited_before: HashSet<usize> = state
            .iter()
            .enumerate()
            .filter(|(_, s)| s.is_some())
            .map(|(i, _)| i)
            .collect();
        run(target_idx, 1, scope_seed, insns, &pos_of, pool, &mut state);
        let newest = state
            .iter()
            .enumerate()
            .filter(|(i, s)| s.is_some() && !visited_before.contains(i))
            .map(|(i, _)| i)
            .max();
        if let Some(idx) = newest {
            let (_, sc) = state[idx].unwrap_or((0, scope_seed));
            handler_scope = Some(sc + scope_delta(insns[idx].op.as_ref()));
        }
    }

    insns
        .iter()
        .enumerate()
        .map(|(i, ins)| {
            let (stack_pos, scope_pos) = state[i].unwrap_or((0, 0));
            InsnStats {
                stack_pos,
                scope_pos,
                delta: stack_delta(pool, ins.op.as_ref()),
            }
        })
        .collect()
}
