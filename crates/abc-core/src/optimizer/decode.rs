//! Decode a verifier [`MethodBody`] into [`IrMethod`] (see `ir`).

#![expect(
    clippy::cast_possible_wrap,
    reason = "code_len and pcs come from in-memory buffers; i64 targets cannot overflow"
)]

use std::collections::HashMap;

use crate::constant_pool::{ConstantPool, MINOR_WITH_DECIMAL};
use crate::op::{OP_CONVERT_M_P, OP_PUSHDECIMAL, OP_PUSHFLOAT};
use crate::verify::decode::{Instr, SwitchTargets, decode};
use crate::verify::tables::{Form, spec};
use crate::verify::{ExceptionEntry, MethodBody};

use super::analysis::analyze_frames;
use super::cfg::{build_blocks, reachable_instrs};
use super::ir::{CodePos, IrDebug, IrError, IrException, IrInstr, IrMethod, IrSwitch, TargetRef};

fn target_ref(t: i64, by_pc: &HashMap<usize, u32>, code_len: usize) -> TargetRef {
    if let Ok(u) = usize::try_from(t)
        && let Some(&idx) = by_pc.get(&u)
    {
        return TargetRef::Instr(idx);
    }
    if t == code_len as i64 {
        TargetRef::EndOfCode
    } else {
        TargetRef::BeyondCode(t)
    }
}

fn code_pos(
    pos: u32,
    by_pc: &HashMap<usize, u32>,
    code_len: usize,
    index: usize,
    field: &'static str,
) -> Result<CodePos, IrError> {
    let p = pos as usize;
    if let Some(&idx) = by_pc.get(&p) {
        return Ok(CodePos::Instr(idx));
    }
    if p == code_len {
        return Ok(CodePos::EndOfCode);
    }
    Err(IrError::InvalidException {
        index,
        reason: match field {
            "from" => "from not on a boundary",
            "to" => "to not on a boundary",
            _ => "target not on a boundary",
        },
    })
}

fn convert_instr(
    ins: &Instr,
    by_pc: &HashMap<usize, u32>,
    code_len: usize,
) -> Result<IrInstr, IrError> {
    let sp = spec(ins.op).ok_or(IrError::UnsupportedOpcode {
        pc: ins.pc,
        opcode: ins.op,
        reason: "opcode not in verifier table",
    })?;
    let mut out = IrInstr {
        op: ins.op,
        operands: Vec::new(),
        branch: None,
        switch: None,
        debug: None,
        orig_pc: ins.pc,
    };
    match sp.form {
        Form::None => {}
        Form::U8 | Form::U30 => out.operands.push(ins.a),
        Form::U30x2 => {
            out.operands.push(ins.a);
            out.operands.push(ins.b);
        }
        Form::S24 => {
            out.branch = ins.target.map(|t| target_ref(t, by_pc, code_len));
        }
        Form::LookupSwitch => {
            let sw: &SwitchTargets = ins.switch.as_ref().ok_or_else(|| {
                IrError::InvalidIr(format!("lookupswitch at pc {} missing cases", ins.pc))
            })?;
            out.switch = Some(IrSwitch {
                default: target_ref(sw.default, by_pc, code_len),
                cases: sw
                    .cases
                    .iter()
                    .map(|&t| target_ref(t, by_pc, code_len))
                    .collect(),
            });
        }
        Form::Debug => {
            out.debug = Some(IrDebug {
                kind: ins.debug_type,
                name: ins.a,
                slot: ins.debug_slot,
                line: ins.b,
            });
        }
    }
    Ok(out)
}

/// Decode one method body into IR. `local_floor` is the recomputed
/// `max_locals` lower bound (`1 + param_count`). Fails with a bounded
/// [`IrError`] on unknown/truncated/unsupported input, misaligned
/// targets, invalid exceptions, or frame underflow — never panics.
#[expect(
    clippy::too_many_lines,
    reason = "decode pipeline: gates, exceptions, targets, frames, blocks (see optimizer-ir.md)"
)]
pub fn decode_method_to_ir(
    pool: &ConstantPool,
    minor: u16,
    local_floor: u32,
    body: &MethodBody,
) -> Result<IrMethod, IrError> {
    if body.code.is_empty() {
        return Err(IrError::EmptyBody);
    }
    let raw = decode(&body.code)?;
    let code_len = body.code.len();
    let count = raw.len();
    let by_pc: HashMap<usize, u32> = raw
        .iter()
        .enumerate()
        .map(|(i, ins)| (ins.pc, u32::try_from(i).unwrap_or(u32::MAX)))
        .collect();
    let mut instrs = Vec::with_capacity(count);
    for ins in &raw {
        // Version gates the verifier table alone does not express
        // (see optimizer-ir.md §5): numeric-pool pushes have no pool
        // here, and `convert_m_p`'s operand exists only at minor>=17
        // (Decoder.java reads it unconditionally; Flex 46.16 never
        // emits the opcode, so refuse below 17 rather than guess).
        if matches!(ins.op, OP_PUSHFLOAT | OP_PUSHDECIMAL) {
            return Err(IrError::UnsupportedOpcode {
                pc: ins.pc,
                opcode: ins.op,
                reason: "version-gated numeric pool (pushfloat/pushdecimal) not modelled",
            });
        }
        if ins.op == OP_CONVERT_M_P && minor < MINOR_WITH_DECIMAL {
            return Err(IrError::UnsupportedOpcode {
                pc: ins.pc,
                opcode: ins.op,
                reason: "convert_m_p operand only defined at minor >= 17",
            });
        }
        instrs.push(convert_instr(ins, &by_pc, code_len)?);
    }
    let mut exceptions = Vec::with_capacity(body.exceptions.len());
    for (i, e) in body.exceptions.iter().enumerate() {
        let ex: ExceptionEntry = *e;
        let from = code_pos(ex.from, &by_pc, code_len, i, "from")?;
        let to = code_pos(ex.to, &by_pc, code_len, i, "to")?;
        let target = code_pos(ex.target, &by_pc, code_len, i, "target")?;
        if target == CodePos::EndOfCode {
            return Err(IrError::InvalidException {
                index: i,
                reason: "handler target is code end (no handler instruction)",
            });
        }
        exceptions.push(IrException {
            from,
            to,
            target,
            type_name: ex.type_name,
            name: ex.name,
        });
    }
    let reachable = reachable_instrs(&instrs, &exceptions);
    // Reachable branch targets must land on instructions; switch
    // targets must always (the emitter cannot encode other forms).
    for (i, ins) in instrs.iter().enumerate() {
        if let Some(sw) = &ins.switch {
            let bad = sw.default.instr_index().is_none()
                || sw.cases.iter().any(|c| c.instr_index().is_none());
            if bad {
                return Err(IrError::MisalignedTarget {
                    pc: ins.orig_pc,
                    target: -1,
                });
            }
            // Case order is a structural invariant the verifier
            // checks before stack flow; judge it before frames too.
            let mut prev: Option<u32> = None;
            for &c in &sw.cases {
                let ti = c.instr_index().unwrap_or(u32::MAX);
                if let Some(p) = prev
                    && ti < p
                {
                    return Err(IrError::InvalidIr(format!(
                        "instruction {i} switch cases unsorted"
                    )));
                }
                prev = Some(ti);
            }
        }
        if reachable[i]
            && let Some(b) = ins.branch
            && b.instr_index().is_none()
        {
            let t = match b {
                TargetRef::EndOfCode => code_len as i64,
                TargetRef::BeyondCode(v) => v,
                TargetRef::Instr(_) => i64::MIN,
            };
            return Err(IrError::MisalignedTarget {
                pc: ins.orig_pc,
                target: t,
            });
        }
    }
    let frames = analyze_frames(pool, &instrs, &exceptions, body.scope_depth)?;
    let mut blocks = build_blocks(&instrs, &exceptions, &reachable);
    for blk in &mut blocks {
        blk.frame.entry = frames.entries.get(blk.start as usize).copied().flatten();
        let mut peak_stack = 0u32;
        let mut peak_scope = 0u32;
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
        method: body.method,
        minor,
        instrs,
        blocks,
        exceptions,
        scope_depth: body.scope_depth,
        local_floor,
        declared_max_stack: body.max_stack,
        declared_max_locals: body.max_registers,
        declared_max_scope: body.max_scope,
        instr_frames: frames.entries,
        peaks: frames.peaks,
    };
    super::analysis::validate(&ir)?;
    Ok(ir)
}
