//! Single-pass code parser: raw bytes → remappable instructions.

use crate::reader::Writer;

use super::operands::{operand_shape, read_s24_at, read_u30_at, Operand};
use super::MergeError;

/// One parsed instruction (operands decoded where they need remapping).
pub(crate) struct Instr {
    pub(crate) old_start: usize,
    pub(crate) old_end: usize,
    pub(crate) opcode: u8,
    /// Remappable operand values in wire order (branch offsets and
    /// lookupswitch targets stored as absolute old positions).
    pub(crate) operands: Vec<OperandValue>,
    /// Raw bytes for opaque operands (u8/u30 params), copied verbatim.
    pub(crate) raw: Vec<u8>,
    /// Original `s24` values (branch fallback, mirrors pass 1).
    pub(crate) orig_s24: Vec<i32>,
    /// Whether this instruction survives (debug ops drop when `!debug`).
    pub(crate) keep: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum OperandValue {
    PoolIndex(u32, CpKind),
    Method(u32),
    Class(u32),
    BranchTarget(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CpKind {
    Str,
    Ns,
    Int,
    Uint,
    Double,
    Decimal,
    Mn,
}

fn blank_instr(old_start: usize, opcode: u8) -> Instr {
    Instr {
        old_start,
        old_end: 0,
        opcode,
        operands: Vec::new(),
        raw: Vec::new(),
        orig_s24: Vec::new(),
        keep: true,
    }
}

/// Parse a `Branch` operand (offset → absolute old target).
fn parse_branch(code: &[u8], pos: &mut usize, instr: &mut Instr) -> Result<(), MergeError> {
    let offset = read_s24_at(code, pos)?;
    instr.orig_s24.push(offset);
    let target = (*pos as i64 + i64::from(offset)) as usize;
    instr.operands.push(OperandValue::BranchTarget(target));
    Ok(())
}

/// Parse a `Switch` operand (targets relative to the opcode; the case
/// count is stashed in `raw` for the emitter).
fn parse_switch(
    code: &[u8],
    pos: &mut usize,
    op_pos: usize,
    instr: &mut Instr,
) -> Result<(), MergeError> {
    let default = read_s24_at(code, pos)?;
    instr.orig_s24.push(default);
    instr.operands.push(OperandValue::BranchTarget(
        (op_pos as i64 + i64::from(default)) as usize,
    ));
    let case_count = read_u30_at(code, pos)?;
    for _ in 0..case_count.saturating_add(1) {
        let off = read_s24_at(code, pos)?;
        instr.orig_s24.push(off);
        instr.operands.push(OperandValue::BranchTarget(
            (op_pos as i64 + i64::from(off)) as usize,
        ));
    }
    // `raw` keeps just the case-count field; default/case
    // s24s are rebuilt at emit (relative to the opcode).
    let mut w = Writer::new();
    w.write_u30(case_count);
    instr.raw = w.into_inner();
    Ok(())
}

/// Parse one pool-carrying operand into a remappable index.
fn parse_pool_operand(
    code: &[u8],
    pos: &mut usize,
    shape: Operand,
    instr: &mut Instr,
) -> Result<(), MergeError> {
    let v = read_u30_at(code, pos)?;
    let kind = match shape {
        Operand::Str => CpKind::Str,
        Operand::Ns => CpKind::Ns,
        Operand::Int => CpKind::Int,
        Operand::Uint => CpKind::Uint,
        Operand::Double => CpKind::Double,
        Operand::Decimal => CpKind::Decimal,
        _ => CpKind::Mn,
    };
    instr.operands.push(OperandValue::PoolIndex(v, kind));
    Ok(())
}

/// Parse a `Debug`/`DebugLine`/`DebugFile` operand (whole op vanishes when
/// `!debug`).
fn parse_debug(
    code: &[u8],
    pos: &mut usize,
    instr: &mut Instr,
    debug: bool,
    shape: Operand,
) -> Result<(), MergeError> {
    if shape == Operand::DebugFile {
        let v = read_u30_at(code, pos)?;
        if debug {
            instr.operands.push(OperandValue::PoolIndex(v, CpKind::Str));
        } else {
            instr.keep = false;
        }
        return Ok(());
    }
    if shape == Operand::DebugLine {
        if debug {
            let start = *pos;
            read_u30_at(code, pos)?;
            instr.raw.extend_from_slice(&code[start..*pos]);
        } else {
            read_u30_at(code, pos)?;
            instr.keep = false;
        }
        return Ok(());
    }
    if debug {
        let b = *code.get(*pos).ok_or(MergeError::TruncatedCode)?;
        *pos += 1;
        instr.raw.push(b);
        let v = read_u30_at(code, pos)?;
        instr.operands.push(OperandValue::PoolIndex(v, CpKind::Str));
        let b2 = *code.get(*pos).ok_or(MergeError::TruncatedCode)?;
        *pos += 1;
        instr.raw.push(b2);
        let start = *pos;
        read_u30_at(code, pos)?;
        instr.raw.extend_from_slice(&code[start..*pos]);
    } else {
        // `disableDebugging`: the whole op vanishes.
        let _ = code.get(*pos).ok_or(MergeError::TruncatedCode)?;
        *pos += 1;
        read_u30_at(code, pos)?;
        let _ = code.get(*pos).ok_or(MergeError::TruncatedCode)?;
        *pos += 1;
        read_u30_at(code, pos)?;
        instr.keep = false;
    }
    Ok(())
}

pub(crate) fn parse_code(code: &[u8], debug: bool) -> Result<Vec<Instr>, MergeError> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos < code.len() {
        let old_start = pos;
        let opcode = code[pos];
        pos += 1;
        let shape = operand_shape(opcode)?;
        let mut instr = blank_instr(old_start, opcode);
        match shape {
            Operand::None => {}
            Operand::Byte => {
                let b = *code.get(pos).ok_or(MergeError::TruncatedCode)?;
                pos += 1;
                instr.raw.push(b);
            }
            Operand::U30 | Operand::ExIndex => {
                let start = pos;
                read_u30_at(code, &mut pos)?;
                instr.raw.extend_from_slice(&code[start..pos]);
            }
            Operand::U30Pair => {
                let start = pos;
                read_u30_at(code, &mut pos)?;
                read_u30_at(code, &mut pos)?;
                instr.raw.extend_from_slice(&code[start..pos]);
            }
            Operand::Branch => {
                parse_branch(code, &mut pos, &mut instr)?;
            }
            Operand::Switch => {
                parse_switch(code, &mut pos, old_start, &mut instr)?;
            }
            shape @ (Operand::Str
            | Operand::Ns
            | Operand::Int
            | Operand::Uint
            | Operand::Double
            | Operand::Decimal
            | Operand::Mn) => {
                parse_pool_operand(code, &mut pos, shape, &mut instr)?;
            }
            Operand::MnArgc => {
                let v = read_u30_at(code, &mut pos)?;
                instr.operands.push(OperandValue::PoolIndex(v, CpKind::Mn));
                let start = pos;
                read_u30_at(code, &mut pos)?;
                instr.raw.extend_from_slice(&code[start..pos]);
            }
            Operand::Method => {
                let v = read_u30_at(code, &mut pos)?;
                instr.operands.push(OperandValue::Method(v));
            }
            Operand::MethodArgc => {
                let v = read_u30_at(code, &mut pos)?;
                instr.operands.push(OperandValue::Method(v));
                let start = pos;
                read_u30_at(code, &mut pos)?;
                instr.raw.extend_from_slice(&code[start..pos]);
            }
            Operand::Class => {
                let v = read_u30_at(code, &mut pos)?;
                instr.operands.push(OperandValue::Class(v));
            }
            shape @ (Operand::Debug | Operand::DebugLine | Operand::DebugFile) => {
                parse_debug(code, &mut pos, &mut instr, debug, shape)?;
            }
        }
        instr.old_end = pos;
        out.push(instr);
    }
    Ok(out)
}
