//! Stage 5 hazard scan, per-candidate blocks, and script
//! definition-site validation (see `super::reach`).

use std::collections::HashSet;

use crate::constant_pool::ConstantPool;
use crate::model::{Abc, Trait};
use crate::op::{
    OP_BKPTLINE, OP_DEBUG, OP_DEBUGFILE, OP_DEBUGLINE, OP_FINDPROPSTRICT, OP_GETLEX, OP_GETLOCAL0,
    OP_GETLOCAL1, OP_GETLOCAL2, OP_GETLOCAL3, OP_GETPROPERTY, OP_GETSCOPEOBJECT, OP_INITPROPERTY,
    OP_LABEL, OP_NEWCLASS, OP_NOP, OP_POP, OP_POPSCOPE, OP_PUSHNULL, OP_PUSHSCOPE, OP_RETURNVOID,
};
use crate::verify::tables::{PoolKind, spec};

use super::ir::{IrMethod, TargetRef};
use super::reach::{
    BLOCK_DEFINITION, BLOCK_PATTERN, BLOCK_PLACEHOLDER, DefinitionSite, SKIP_LOADER, SKIP_LOOKUP,
    SKIP_RUNTIME_NAME,
};
use super::reach_names::{is_runtime_mn, mn_local};

/// Multinames the file actually uses for typing/lookup: body
/// operands, method signatures, slot/const trait types, exception
/// types. (Trait *names* are definitions, not uses.)
pub(crate) fn used_multinames(abc: &Abc, irs: &[IrMethod]) -> Vec<u32> {
    let mut seen: HashSet<u32> = HashSet::new();
    let mut out: Vec<u32> = Vec::new();
    let push = |mn: u32, seen: &mut HashSet<u32>, out: &mut Vec<u32>| {
        if mn != 0 && seen.insert(mn) {
            out.push(mn);
        }
    };
    for m in &abc.methods {
        push(m.return_type.raw(), &mut seen, &mut out);
        for &p in &m.params {
            push(p.raw(), &mut seen, &mut out);
        }
    }
    let trait_type = |t: &Trait, seen: &mut HashSet<u32>, out: &mut Vec<u32>| {
        if matches!(t.wire_tag(), 0 | 6) {
            push(t.target, seen, out);
        }
    };
    for s in &abc.scripts {
        for t in &s.traits {
            trait_type(t, &mut seen, &mut out);
        }
    }
    for inst in &abc.instances {
        for t in &inst.traits {
            trait_type(t, &mut seen, &mut out);
        }
    }
    for c in &abc.classes {
        for t in &c.traits {
            trait_type(t, &mut seen, &mut out);
        }
    }
    for b in &abc.bodies {
        for t in &b.traits {
            trait_type(t, &mut seen, &mut out);
        }
        for e in &b.exceptions {
            push(e.type_name.raw(), &mut seen, &mut out);
        }
    }
    for ir in irs {
        for ins in &ir.instrs {
            if spec(ins.op).is_some_and(|sp| sp.pool == Some(PoolKind::Multiname)) {
                push(ins.a(), &mut seen, &mut out);
            }
        }
    }
    out
}

/// Global hazards: any hit blocks the whole file (see stage 5 doc).
pub(crate) fn hazard_skip(pool: &ConstantPool, used: &[u32]) -> Option<&'static str> {
    const LOOKUP: [&[u8]; 5] = [
        b"getDefinitionByName",
        b"describeType",
        b"hasDefinition",
        b"getDefinition",
        b"ApplicationDomain",
    ];
    for &mn in used {
        if is_runtime_mn(pool, mn) {
            return Some(SKIP_RUNTIME_NAME);
        }
        let Some(local) = mn_local(pool, mn) else {
            continue;
        };
        if LOOKUP.contains(&local.as_slice()) {
            return Some(SKIP_LOOKUP);
        }
        if local == b"Loader" || local == b"LoaderContext" {
            return Some(SKIP_LOADER);
        }
    }
    None
}

/// Every index reference in the unified model must be in bounds
/// (the verifier does not check trait/init references).
pub(crate) fn refs_in_bounds(abc: &Abc) -> bool {
    let (nm, nc) = (abc.methods.len(), abc.classes.len());
    let trait_ok = |t: &Trait| match t.wire_tag() {
        1..=3 | 5 => (t.target as usize) < nm,
        4 => (t.target as usize) < nc,
        _ => true,
    };
    abc.scripts
        .iter()
        .all(|s| s.init_method.get() < nm && s.traits.iter().all(trait_ok))
        && abc
            .instances
            .iter()
            .all(|i| i.init_method.get() < nm && i.traits.iter().all(trait_ok))
        && abc
            .classes
            .iter()
            .all(|c| c.init_method.get() < nm && c.traits.iter().all(trait_ok))
        && abc
            .bodies
            .iter()
            .all(|b| b.method.get() < nm && b.traits.iter().all(trait_ok))
}

/// Provably effect-free class initializer: emitter-empty shape
/// (`getlocal0; pushscope; returnvoid` plus debug) — only
/// debug/scope-neutral/register-read ops ending in `returnvoid`,
/// no exceptions, no activation traits. Any static field
/// initialization (calls, stores) disqualifies the class.
pub(crate) fn trivial_cinit(abc: &Abc, irs: &[IrMethod], class: usize) -> bool {
    let method = abc.classes[class].init_method;
    let Some(pos) = abc.bodies.iter().position(|b| b.method == method) else {
        return false;
    };
    let body = &abc.bodies[pos];
    if !body.exceptions.is_empty() || !body.traits.is_empty() {
        return false;
    }
    let Some(ir) = irs.get(pos) else {
        return false;
    };
    !ir.instrs.is_empty()
        && ir.exceptions.is_empty()
        && ir.instrs.last().is_some_and(|i| i.op == OP_RETURNVOID)
        && ir.instrs.iter().all(|i| {
            matches!(
                i.op,
                OP_NOP
                    | OP_LABEL
                    | OP_DEBUG
                    | OP_DEBUGLINE
                    | OP_DEBUGFILE
                    | OP_BKPTLINE
                    | OP_GETLOCAL0
                    | OP_GETLOCAL1
                    | OP_GETLOCAL2
                    | OP_GETLOCAL3
                    | OP_PUSHSCOPE
                    | OP_POPSCOPE
                    | OP_RETURNVOID
            )
        })
}

/// Pre-`newclass` run ops. `OP_GETLEX` is the fused
/// `findpropstrict`+`getproperty` scope lookup the PostLink
/// merge emits (`getscopeobject; getlex; pushscope; getlex;
/// newclass`): the same lookup the unfused ops perform, so it
/// belongs to the dance window on exactly the same terms
/// (stage 5b — the movie pipeline merges before optimizing, so
/// the emitter-only shape never reaches the pass there).
const PRE_OPS: [u8; 12] = [
    OP_GETSCOPEOBJECT,
    OP_FINDPROPSTRICT,
    OP_GETPROPERTY,
    OP_GETLEX,
    OP_PUSHSCOPE,
    OP_PUSHNULL,
    OP_NOP,
    OP_LABEL,
    OP_DEBUG,
    OP_DEBUGLINE,
    OP_DEBUGFILE,
    OP_BKPTLINE,
];

/// Validate the script-init definition dance for `class` and return
/// its excision window, or the reason it is unsupported.
#[expect(
    clippy::too_many_lines,
    reason = "single-pattern validation: every check is load-bearing"
)]
pub(crate) fn definition_site(
    abc: &Abc,
    irs: &[IrMethod],
    class: u32,
) -> Result<DefinitionSite, &'static str> {
    let mut found: Option<(usize, usize, u32, u32)> = None; // script, trait_pos, trait name mn, init method
    for (si, s) in abc.scripts.iter().enumerate() {
        for (ti, t) in s.traits.iter().enumerate() {
            if t.wire_tag() == 4 && t.target == class {
                if found.is_some() {
                    return Err(BLOCK_DEFINITION);
                }
                if t.slot_or_disp == 0 {
                    return Err(BLOCK_PLACEHOLDER);
                }
                found = Some((si, ti, t.name.raw(), s.init_method.raw()));
            }
        }
    }
    let Some((script, trait_pos, trait_name, init_method)) = found else {
        return Err(BLOCK_DEFINITION);
    };
    let Some(body) = abc
        .bodies
        .iter()
        .position(|b| b.method.raw() == init_method)
    else {
        return Err(BLOCK_DEFINITION);
    };
    let Some(ir) = irs.get(body) else {
        return Err(BLOCK_DEFINITION);
    };
    let news: Vec<usize> = ir
        .instrs
        .iter()
        .enumerate()
        .filter(|(_, i)| i.op == OP_NEWCLASS && i.a() == class)
        .map(|(i, _)| i)
        .collect();
    if news.len() != 1 {
        return Err(BLOCK_PATTERN);
    }
    let nc = news[0];
    // Post-newclass segment: popscopes (debug tolerated) to initproperty.
    let mut end: Option<usize> = None;
    for (i, ins) in ir.instrs.iter().enumerate().skip(nc + 1) {
        if ins.op == OP_NEWCLASS {
            return Err(BLOCK_PATTERN);
        }
        if ins.op == OP_INITPROPERTY && ins.a() == trait_name {
            end = Some(i);
            break;
        }
        if !matches!(
            ins.op,
            OP_POPSCOPE
                | OP_NOP
                | OP_LABEL
                | OP_DEBUG
                | OP_DEBUGLINE
                | OP_DEBUGFILE
                | OP_BKPTLINE
                | OP_POP
        ) {
            return Err(BLOCK_PATTERN);
        }
    }
    let Some(end) = end else {
        return Err(BLOCK_PATTERN);
    };
    // Pre-newclass run back toward the dance leader. The run may
    // swallow the script-init's prologue `pushscope` (dance 1), so
    // trim neutral head ops before requiring the leader shape.
    let mut start = nc;
    while start > 0 && PRE_OPS.contains(&ir.instrs[start - 1].op) {
        start -= 1;
    }
    while start < nc
        && matches!(
            ir.instrs[start].op,
            OP_PUSHSCOPE | OP_NOP | OP_LABEL | OP_DEBUG | OP_DEBUGLINE | OP_DEBUGFILE | OP_BKPTLINE
        )
    {
        start += 1;
    }
    if !matches!(ir.instrs[start].op, OP_GETSCOPEOBJECT | OP_FINDPROPSTRICT) {
        return Err(BLOCK_PATTERN);
    }
    // Frames: net-zero window, fully reachable.
    let (Some(fs), Some(fe)) = (
        ir.instr_frames.get(start).copied().flatten(),
        ir.instr_frames.get(end + 1).copied().flatten(),
    ) else {
        return Err(BLOCK_PATTERN);
    };
    if fs.stack_depth != fe.stack_depth || fs.scope_depth != fe.scope_depth {
        return Err(BLOCK_PATTERN);
    }
    if ir.instr_frames[start..=end].iter().any(Option::is_none) {
        return Err(BLOCK_PATTERN);
    }
    // No branch/switch lands strictly inside; exception boundaries
    // and handlers likewise (window edges are fine: removal remaps
    // them to the window continuation / after-window).
    let inside = |t: u32| (t as usize) > start && (t as usize) <= end;
    for ins in &ir.instrs {
        let mut targets: Vec<TargetRef> = Vec::new();
        if let Some(b) = ins.branch {
            targets.push(b);
        }
        if let Some(sw) = &ins.switch {
            targets.push(sw.default);
            targets.extend(sw.cases.iter().copied());
        }
        if targets.iter().filter_map(|t| t.instr_index()).any(inside) {
            return Err(BLOCK_PATTERN);
        }
    }
    let len = ir.instrs.len();
    for e in &ir.exceptions {
        if e.handler_instr().is_some_and(inside)
            || inside(e.from.index(len))
            || inside(e.to.index(len))
        {
            return Err(BLOCK_PATTERN);
        }
    }
    Ok(DefinitionSite {
        class,
        script,
        trait_pos,
        body,
        start,
        end,
    })
}
