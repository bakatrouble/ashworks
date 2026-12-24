// SPDX-License-Identifier: LGPL-3.0-or-later
//! Compile-time constant recognition and constant-pool
//! default encoding (extracted from `program` for the
//! layout line cap): `const_value` mirrors the reference
//! `ByteCodeFactory.ConstantValue` shapes.

use super::decls::number_const;
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Compile-time constant (same shapes [`Self::const_value`]
    /// accepts), pool-free.
    pub(super) fn is_const_literal(e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Str(_) | A::ExprKind::Bool(_) | A::ExprKind::Null => true,
            A::ExprKind::Number(raw) => {
                let r = raw.trim();
                if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X")) {
                    return u32::from_str_radix(hex, 16).is_ok();
                }
                if let Some(core) = super::decimal128::decimal_core(r) {
                    return super::decimal128::rep_for(core, false).is_some();
                }
                let r = super::decimal128::strip_double_suffix(r);
                let is_float = r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E'));
                if !is_float {
                    return r.parse::<i32>().is_ok() || r.parse::<u32>().is_ok();
                }
                r.parse::<f64>().is_ok()
            }
            _ => false,
        }
    }

    /// Fold a constant number to `f64` (reference `use_Number` double defaults).
    fn const_f64(e: &A::Expr) -> Option<f64> {
        match &e.kind {
            A::ExprKind::Number(raw) => {
                let r = super::decimal128::strip_double_suffix(raw.trim());
                if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X")) {
                    return u32::from_str_radix(hex, 16).ok().map(f64::from);
                }
                if let Ok(v) = r.parse::<i32>() {
                    return Some(f64::from(v));
                }
                if let Ok(v) = r.parse::<u32>() {
                    return Some(f64::from(v));
                }
                r.parse::<f64>().ok()
            }
            A::ExprKind::Binary { op, left, right }
                if matches!(
                    op,
                    A::BinOp::Add | A::BinOp::Sub | A::BinOp::Mul | A::BinOp::Div | A::BinOp::Mod
                ) =>
            {
                let l = Self::const_f64(left)?;
                let r = Self::const_f64(right)?;
                Some(match op {
                    A::BinOp::Add => l + r,
                    A::BinOp::Sub => l - r,
                    A::BinOp::Mul => l * r,
                    A::BinOp::Div => l / r,
                    _ => l % r,
                })
            }
            A::ExprKind::Unary { op, operand } if matches!(op, A::UnOp::Neg | A::UnOp::Plus) => {
                let v = Self::const_f64(operand)?;
                Some(if matches!(op, A::UnOp::Neg) { -v } else { v })
            }
            A::ExprKind::Paren(items) if items.len() == 1 => Self::const_f64(&items[0]),
            _ => None,
        }
    }

    /// Constant-pool default `(pool_index, kind)`; kinds mirror
    /// `ByteCodeFactory.ConstantValue` (arithmetic folds to `Double`).
    pub(super) fn const_value(&mut self, e: &A::Expr) -> Option<(u32, u8)> {
        match &e.kind {
            A::ExprKind::Str(s) => Some((self.pool.string(s), 0x01)),
            A::ExprKind::Number(raw) => number_const(self, raw),
            A::ExprKind::Unary {
                op: A::UnOp::Neg | A::UnOp::Plus,
                ..
            } => {
                let d = Self::const_f64(e)?;
                Some((self.pool.double_bits(d.to_bits()), 0x06))
            }
            A::ExprKind::Paren(items) if items.len() == 1 => self.const_value(&items[0]),
            // Bool/null defaults carry the kind byte itself as the
            // (nonzero) value index, mirroring the reference encoder.
            A::ExprKind::Bool(true) => Some((0x0b, 0x0b)),
            A::ExprKind::Bool(false) => Some((0x0a, 0x0a)),
            A::ExprKind::Null => Some((0x0c, 0x0c)),
            A::ExprKind::Binary { op, left, right }
                if matches!(
                    op,
                    A::BinOp::Add | A::BinOp::Sub | A::BinOp::Mul | A::BinOp::Div | A::BinOp::Mod
                ) =>
            {
                let l = Self::const_f64(left)?;
                let r = Self::const_f64(right)?;
                let d = match op {
                    A::BinOp::Add => l + r,
                    A::BinOp::Sub => l - r,
                    A::BinOp::Mul => l * r,
                    A::BinOp::Div => l / r,
                    _ => l % r,
                };
                Some((self.pool.double_bits(d.to_bits()), 0x06))
            }
            _ => None,
        }
    }
}
