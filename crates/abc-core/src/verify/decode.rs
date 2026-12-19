//! Linear instruction decode: opcode walk with operand capture.
//!
//! Mirrors the reference `Decoder.Opcodes.decode` walk (operand widths and
//! `lookupswitch` layout). Branch displacements are resolved to absolute
//! code offsets here; boundary/pool validation lives in the checks module.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "s24 displacements and u30 operands are bounded by the AVM2 encoding"
)]

use super::VerifyError;
use super::tables::{Form, spec};

/// `lookupswitch` successors (absolute code offsets).
#[derive(Clone, Debug)]
pub(crate) struct SwitchTargets {
    pub default: i64,
    pub cases: Vec<i64>,
    /// Raw case displacements, for the sorted/unique check.
    pub raw_cases: Vec<i32>,
}

/// One decoded instruction.
#[derive(Clone, Debug)]
pub(crate) struct Instr {
    pub pc: usize,
    pub op: u8,
    /// Offset just past this instruction.
    pub next: usize,
    /// First `u30` operand (or the `u8` operand, zero-extended).
    pub a: u32,
    /// Second `u30` operand (argc / second register), else 0.
    pub b: u32,
    /// Absolute branch target for `s24` branches.
    pub target: Option<i64>,
    pub switch: Option<SwitchTargets>,
    /// `debug` type byte (0 = local, 1 = file, 2 = line), else 0.
    pub debug_type: u8,
    /// `debug` slot/register byte, else 0.
    pub debug_slot: u8,
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl Cursor<'_> {
    fn byte(&mut self) -> Option<u8> {
        let v = self.buf.get(self.pos)?;
        self.pos += 1;
        Some(*v)
    }

    fn u30(&mut self) -> Option<u32> {
        let mut result = u32::from(self.byte()?);
        if result & 0x80 == 0 {
            return Some(result);
        }
        result = (result & 0x7f) | (u32::from(self.byte()?) << 7);
        if result & 0x4000 == 0 {
            return Some(result);
        }
        result = (result & 0x3fff) | (u32::from(self.byte()?) << 14);
        if result & 0x20_0000 == 0 {
            return Some(result);
        }
        result = (result & 0x1f_ffff) | (u32::from(self.byte()?) << 21);
        if result & 0x1000_0000 == 0 {
            return Some(result);
        }
        let fifth = u32::from(self.byte()?);
        Some((result & 0x0fff_ffff) | fifth.wrapping_shl(28))
    }

    fn s24(&mut self) -> Option<i32> {
        let lo = u32::from(self.byte()?);
        let mid = u32::from(self.byte()?);
        let hi = u32::from(self.byte()?);
        let v = lo | (mid << 8) | (hi << 16);
        Some(if v & 0x80_0000 != 0 {
            (v as i32) - (1 << 24)
        } else {
            v as i32
        })
    }
}

fn truncated(pc: usize) -> VerifyError {
    VerifyError::TruncatedOperand { pc }
}

/// Decode the whole code slice linearly. Fails on the first unknown opcode
/// or truncated operand; never panics on malformed input.
pub(crate) fn decode(code: &[u8]) -> Result<Vec<Instr>, VerifyError> {
    let mut cur = Cursor { buf: code, pos: 0 };
    let mut out = Vec::new();
    while cur.pos < code.len() {
        let pc = cur.pos;
        let op = cur.byte().ok_or_else(|| truncated(pc))?;
        let Some(sp) = spec(op) else {
            return Err(VerifyError::UnknownOpcode { pc, opcode: op });
        };
        let mut ins = Instr {
            pc,
            op,
            next: pc,
            a: 0,
            b: 0,
            target: None,
            switch: None,
            debug_type: 0,
            debug_slot: 0,
        };
        match sp.form {
            Form::None => {}
            Form::U8 => {
                ins.a = u32::from(cur.byte().ok_or_else(|| truncated(pc))?);
            }
            Form::U30 => {
                ins.a = cur.u30().ok_or_else(|| truncated(pc))?;
            }
            Form::U30x2 => {
                ins.a = cur.u30().ok_or_else(|| truncated(pc))?;
                ins.b = cur.u30().ok_or_else(|| truncated(pc))?;
            }
            Form::S24 => {
                let off = cur.s24().ok_or_else(|| truncated(pc))?;
                ins.target = Some(i64::from(off) + cur.pos as i64);
            }
            Form::LookupSwitch => {
                let base = pc as i64;
                let default_off = cur.s24().ok_or_else(|| truncated(pc))?;
                let count = cur.u30().ok_or_else(|| truncated(pc))?;
                let mut cases = Vec::new();
                let mut raw_cases = Vec::new();
                for _ in 0..count.saturating_add(1) {
                    let off = cur.s24().ok_or_else(|| truncated(pc))?;
                    raw_cases.push(off);
                    cases.push(i64::from(off) + base);
                }
                ins.switch = Some(SwitchTargets {
                    default: i64::from(default_off) + base,
                    cases,
                    raw_cases,
                });
            }
            Form::Debug => {
                ins.debug_type = cur.byte().ok_or_else(|| truncated(pc))?;
                ins.a = cur.u30().ok_or_else(|| truncated(pc))?;
                ins.debug_slot = cur.byte().ok_or_else(|| truncated(pc))?;
                ins.b = cur.u30().ok_or_else(|| truncated(pc))?;
            }
        }
        ins.next = cur.pos;
        out.push(ins);
    }
    Ok(out)
}
