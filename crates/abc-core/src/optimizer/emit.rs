//! IR emitter: re-encode a method body with recomputed branch
//! offsets, exception ranges, and `max_stack` / `max_locals` /
//! `max_scope`. All-or-nothing: any invariant or range failure is a
//! bounded [`IrError`] and no bytes are returned.

#![expect(
    clippy::cast_possible_wrap,
    reason = "pcs and code_len come from in-memory buffers; displacements are range-checked to s24 before encoding"
)]

use crate::constant_pool::ConstantPool;
use crate::reader::{Reader, Writer};
use crate::verify::tables::{Form, spec};
use crate::verify::{ExceptionEntry, MethodBody};

use super::analysis::analyze_frames;
use super::ir::{CodePos, IrError, IrInstr, IrMethod, TargetRef};

/// Encoded byte length of one instruction (offsets are fixed-width
/// `s24`, so sizes do not depend on target values).
fn instr_len(ins: &IrInstr) -> usize {
    let form = spec(ins.op).map_or(Form::None, |s| s.form);
    let mut n = 1usize; // opcode
    match form {
        Form::None => {}
        Form::U8 => n += 1,
        Form::U30 => n += Reader::u30_len(ins.a()),
        Form::U30x2 => n += Reader::u30_len(ins.a()) + Reader::u30_len(ins.b()),
        Form::S24 => n += 3,
        Form::LookupSwitch => {
            let case_count = ins.switch.as_ref().map_or(0, |sw| sw.cases.len());
            let count = case_count.saturating_sub(1);
            n += 3 + Reader::u30_len(u32::try_from(count).unwrap_or(u32::MAX)) + 3 * case_count;
        }
        Form::Debug => {
            let (name, line) = ins.debug.map_or((0, 0), |d| (d.name, d.line));
            n += 1 + Reader::u30_len(name) + 1 + Reader::u30_len(line);
        }
    }
    n
}

const S24_MIN: i64 = -(1 << 23);
const S24_MAX: i64 = (1 << 23) - 1;

fn target_pc(t: TargetRef, pcs: &[usize], code_len: usize, instr: u32) -> Result<usize, IrError> {
    match t {
        TargetRef::Instr(i) => pcs
            .get(i as usize)
            .copied()
            .ok_or_else(|| IrError::InvalidIr(format!("target instruction {i} out of range"))),
        TargetRef::EndOfCode => Ok(code_len),
        TargetRef::BeyondCode(v) => Err(IrError::BranchOutOfRange {
            instr,
            displacement: v,
        }),
    }
}

/// Highest register index referenced by any instruction (`None` when
/// no register operand exists), using the verifier table's
/// local-operand flags plus implicit `getlocal0..3`/`setlocal0..3`
/// and `debug` (type 0) slots.
#[must_use]
pub fn max_register_used(instrs: &[IrInstr]) -> Option<u32> {
    let mut best: Option<u32> = None;
    let note = |r: u32, best: &mut Option<u32>| {
        *best = Some(best.map_or(r, |b| b.max(r)));
    };
    for ins in instrs {
        if let Some(sp) = spec(ins.op) {
            if sp.local_a {
                note(ins.a(), &mut best);
            }
            if sp.local_b {
                note(ins.b(), &mut best);
            }
        }
        if (0xd0..=0xd7).contains(&ins.op) {
            note(u32::from(ins.op & 0x03), &mut best);
        }
        if ins.op == 0xef
            && let Some(d) = ins.debug
            && d.kind == 0
        {
            note(u32::from(d.slot), &mut best);
        }
    }
    best
}

/// Recompute `max_locals` for emission: at least `local_floor`
/// (`1 + param_count`), and past every referenced register.
#[must_use]
fn recomputed_max_locals(ir: &IrMethod) -> u32 {
    let used = max_register_used(&ir.instrs).map_or(0, |m| m.saturating_add(1));
    ir.local_floor.max(used)
}

/// Encode one method body from IR. Branch displacements are relative
/// to the end of the branch instruction; `lookupswitch`
/// displacements are relative to the switch opcode (the verifier's
/// and `Decoder`'s convention).
pub fn encode_method_from_ir(pool: &ConstantPool, ir: &IrMethod) -> Result<MethodBody, IrError> {
    super::analysis::validate(ir)?;
    let frames = analyze_frames(pool, &ir.instrs, &ir.exceptions, ir.scope_depth)?;
    // Layout pass: sizes are target-independent.
    let mut pcs: Vec<usize> = Vec::with_capacity(ir.instrs.len());
    let mut pc = 0usize;
    for ins in &ir.instrs {
        pcs.push(pc);
        pc += instr_len(ins);
    }
    let code_len = pc;
    check_displacements(&ir.instrs, &pcs, code_len)?;
    let mut w = Writer::with_capacity(code_len);
    for (i, ins) in ir.instrs.iter().enumerate() {
        let idx = u32::try_from(i).unwrap_or(u32::MAX);
        encode_instr(&mut w, ins, idx, pcs[i], &pcs, code_len)?;
    }
    let exceptions = ir
        .exceptions
        .iter()
        .map(|e| {
            let pos = |p: CodePos| -> u32 {
                match p {
                    CodePos::Instr(i) => {
                        u32::try_from(pcs.get(i as usize).copied().unwrap_or(code_len))
                            .unwrap_or(u32::MAX)
                    }
                    CodePos::EndOfCode => u32::try_from(code_len).unwrap_or(u32::MAX),
                }
            };
            Ok(ExceptionEntry {
                from: pos(e.from),
                to: pos(e.to),
                target: pos(e.target),
                type_name: e.type_name,
                name: e.name,
            })
        })
        .collect::<Result<Vec<ExceptionEntry>, IrError>>()?;
    Ok(MethodBody {
        method: ir.method,
        max_stack: frames.peaks.peak_stack,
        max_registers: recomputed_max_locals(ir),
        scope_depth: ir.scope_depth,
        max_scope: frames.peaks.peak_scope,
        code: w.into_bytes(),
        exceptions,
    })
}

fn check_displacements(instrs: &[IrInstr], pcs: &[usize], code_len: usize) -> Result<(), IrError> {
    for (i, ins) in instrs.iter().enumerate() {
        let idx = u32::try_from(i).unwrap_or(u32::MAX);
        let base = pcs[i];
        if let Some(b) = ins.branch {
            let t = target_pc(b, pcs, code_len, idx)? as i64;
            let disp = t - (base as i64 + instr_len(ins) as i64);
            if !(S24_MIN..=S24_MAX).contains(&disp) {
                return Err(IrError::BranchOutOfRange {
                    instr: idx,
                    displacement: disp,
                });
            }
            if b == TargetRef::EndOfCode {
                // Reachable ends are rejected at decode; unreachable
                // branch-to-end encodes as displacement to code_len,
                // which the verifier tolerates only unreachable.
                // Surface it instead of guessing: validation above
                // allowed it, so keep the encoded form (verifier
                // will judge) — see optimizer-ir.md.
            }
        }
        if let Some(sw) = &ins.switch {
            let check = |t: TargetRef| -> Result<(), IrError> {
                let tp = target_pc(t, pcs, code_len, idx)? as i64;
                let disp = tp - base as i64;
                if !(S24_MIN..=S24_MAX).contains(&disp) {
                    return Err(IrError::BranchOutOfRange {
                        instr: idx,
                        displacement: disp,
                    });
                }
                Ok(())
            };
            check(sw.default)?;
            for &c in &sw.cases {
                check(c)?;
            }
        }
    }
    Ok(())
}

fn encode_instr(
    w: &mut Writer,
    ins: &IrInstr,
    idx: u32,
    base: usize,
    pcs: &[usize],
    code_len: usize,
) -> Result<(), IrError> {
    let form = spec(ins.op).map_or(Form::None, |s| s.form);
    w.write_u8(ins.op);
    match form {
        Form::None => {}
        Form::U8 => {
            w.write_u8(u8::try_from(ins.a()).unwrap_or(0xff));
        }
        Form::U30 => w.write_u30(ins.a()),
        Form::U30x2 => {
            w.write_u30(ins.a());
            w.write_u30(ins.b());
        }
        Form::S24 => {
            let t = target_pc(
                ins.branch.unwrap_or(TargetRef::EndOfCode),
                pcs,
                code_len,
                idx,
            )? as i64;
            let disp = t - (base as i64 + instr_len(ins) as i64);
            w.write_s24(i32::try_from(disp).unwrap_or(0));
        }
        Form::LookupSwitch => {
            let sw = ins
                .switch
                .as_ref()
                .ok_or_else(|| IrError::InvalidIr(format!("instruction {idx} missing switch")))?;
            let dt = target_pc(sw.default, pcs, code_len, idx)? as i64;
            w.write_s24(i32::try_from(dt - base as i64).unwrap_or(0));
            let count = sw.cases.len().saturating_sub(1);
            w.write_u30(u32::try_from(count).unwrap_or(u32::MAX));
            for &c in &sw.cases {
                let ct = target_pc(c, pcs, code_len, idx)? as i64;
                w.write_s24(i32::try_from(ct - base as i64).unwrap_or(0));
            }
        }
        Form::Debug => {
            let d = ins.debug.ok_or_else(|| {
                IrError::InvalidIr(format!("instruction {idx} missing debug operands"))
            })?;
            w.write_u8(d.kind);
            w.write_u30(d.name);
            w.write_u8(d.slot);
            w.write_u30(d.line);
        }
    }
    Ok(())
}
