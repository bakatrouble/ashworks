//! Leaf-expression lowering: `ash_asc_parser` AST → [`Instr`] list.
//!
//! Each arm mirrors the corresponding `gen_value` arm in
//! `emitter/expressions/mod.rs` (literals in
//! `emitter/expressions/literals.rs`); the number ladder is a
//! transcription of `gen_number`/`gen_double_value` with frame
//! pushes replaced by value-symbolic instructions, sharing the
//! `decimal128` helpers so suffix/decimal handling cannot drift
//! silently (the dual-run tests in `tests/unit/instr_ir.rs` fail
//! on any divergence).

use super::{Instr, Result};
use crate::emitter::EmitError;
use ash_asc_parser::ast as A;

/// Lower one leaf expression. Declines (`UnsupportedInstrLeaf`)
/// for every non-leaf shape; widening the subtree is a later R4
/// slice, never a silent partial lowering.
pub fn lower_leaf(expr: &A::Expr) -> Result<Vec<Instr>> {
    let instr = match &expr.kind {
        A::ExprKind::Null => Instr::PushNull,
        A::ExprKind::Bool(b) => Instr::PushBool(*b),
        A::ExprKind::Number(raw) => return lower_number(raw, expr.span),
        A::ExprKind::Str(s) => Instr::PushString(s.clone()),
        A::ExprKind::Error(_) | A::ExprKind::RawText(_) | A::ExprKind::Undefined => {
            Instr::PushUndefined
        }
        A::ExprKind::NaN | A::ExprKind::DecimalNaN => Instr::PushNan,
        A::ExprKind::Decimal(raw) => return lower_number(raw, expr.span),
        // `this`/`super` both load register 0 in the direct path
        // (`ExprKind::This | Super => fr.getlocal(0)`).
        A::ExprKind::This | A::ExprKind::Super => Instr::GetLocal(0),
        A::ExprKind::Box(inner) => return lower_leaf(inner),
        other => {
            return Err(EmitError::UnsupportedInstrLeaf {
                span: expr.span,
                kind: kind_tag(other),
            });
        }
    };
    Ok(vec![instr])
}

/// Stable tag for the declined shape (diagnostics only; the span
/// carries the position).
fn kind_tag(kind: &A::ExprKind) -> &'static str {
    match kind {
        A::ExprKind::Null => "null",
        A::ExprKind::Bool(_) => "bool",
        A::ExprKind::Number(_) => "number",
        A::ExprKind::Str(_) => "string",
        A::ExprKind::Regex { .. } => "regex",
        A::ExprKind::Xml { .. } => "xml",
        A::ExprKind::Vector { .. } => "vector",
        A::ExprKind::Box(_) => "box",
        A::ExprKind::Coerce { .. } => "coerce",
        A::ExprKind::ToObject(_) => "to-object",
        A::ExprKind::Iterator(_) => "iterator",
        A::ExprKind::Error(_) => "error",
        A::ExprKind::Undefined => "undefined",
        A::ExprKind::NaN => "nan",
        A::ExprKind::DecimalNaN => "decimal-nan",
        A::ExprKind::Decimal(_) => "decimal",
        A::ExprKind::PseudoCall { .. } => "pseudo-call",
        A::ExprKind::RawText(_) => "raw-text",
        A::ExprKind::Array(_) => "array",
        A::ExprKind::Object(_) => "object",
        A::ExprKind::Function(_) => "function",
        A::ExprKind::Ident(_) => "ident",
        A::ExprKind::This => "this",
        A::ExprKind::Super => "super",
        A::ExprKind::Member { .. } => "member",
        A::ExprKind::Qualified(_) => "qualified",
        A::ExprKind::Call { .. } => "call",
        A::ExprKind::New { .. } => "new",
        A::ExprKind::Assign { .. } => "assign",
        A::ExprKind::Binary { .. } => "binary",
        A::ExprKind::Unary { .. } => "unary",
        A::ExprKind::Conditional { .. } => "conditional",
        A::ExprKind::Paren(_) => "paren",
        A::ExprKind::Delete(_) => "delete",
        A::ExprKind::Void(_) => "void",
        A::ExprKind::As { .. } => "as",
        A::ExprKind::Is { .. } => "is",
        A::ExprKind::InstanceOf { .. } => "instanceof",
    }
}

/// Number-literal ladder, transcribed from `gen_number`
/// (`emitter/expressions/literals.rs`): hex integers, the `m`
/// decimal core and the `i`/`u`/`d` suffix forces keep their
/// exact branch order, including the fallthrough where a hex
/// digit string containing `e`/`E` is classified float-shaped
/// and then refused by the `f64` parse.
fn lower_number(raw: &str, span: ash_asc_parser::lexer::Span) -> Result<Vec<Instr>> {
    use crate::emitter::decimal128::{
        IntForce, decimal_core, rep_for, strip_double_suffix, strip_int_suffix,
    };
    let raw = raw.trim();
    let bad = || EmitError::BadNumericLiteral {
        raw: raw.to_string(),
        span,
    };
    // `i`/`u` integer suffix forcing (`ActionBlockEmitter.java
    // :1733-1737` strip + `:1766-1778` coercion).
    let (r, force) = strip_int_suffix(raw);
    // Hex integers (`0x…`).
    if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X"))
        && let Ok(v) = u32::from_str_radix(hex, 16)
    {
        let instr = match force {
            Some(IntForce::Uint) => Instr::PushUint(v),
            Some(IntForce::Int) => {
                Instr::PushInt(crate::emitter::decimal128::forced_int(u128::from(v)))
            }
            None => {
                if let Ok(signed) = i32::try_from(v) {
                    Instr::PushInt(signed)
                } else {
                    Instr::PushUint(v)
                }
            }
        };
        return Ok(vec![instr]);
    }
    if let Some(core) = decimal_core(r) {
        let rep = rep_for(core, false).ok_or_else(bad)?;
        return Ok(vec![Instr::PushDecimal(rep)]);
    }
    let r = strip_double_suffix(r);
    let is_float = r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E'));
    if !is_float {
        match force {
            Some(IntForce::Uint) => {
                let mag: u128 = r.parse().map_err(|_| bad())?;
                return Ok(vec![Instr::PushUint(
                    crate::emitter::decimal128::forced_uint(mag),
                )]);
            }
            Some(IntForce::Int) => {
                let mag: u128 = r.parse().map_err(|_| bad())?;
                return Ok(vec![Instr::PushInt(
                    crate::emitter::decimal128::forced_int(mag),
                )]);
            }
            None => {
                if let Ok(v) = r.parse::<i32>() {
                    return Ok(vec![Instr::PushInt(v)]);
                }
                if let Ok(v) = r.parse::<u32>() {
                    return Ok(vec![Instr::PushUint(v)]);
                }
            }
        }
    } else if force.is_some() {
        // Unreachable from the lexer (suffixes are integer-only
        // there); refuse rather than silently drop the force.
        return Err(bad());
    }
    match r.parse::<f64>() {
        Ok(v) => Ok(vec![double_instr(v)]),
        Err(_) => Err(bad()),
    }
}

/// Double-value ladder, transcribed from `gen_double_value`:
/// `NaN` goes inline; finite nonzero integral values fitting
/// `i32` take the int value; anything else stays a double value.
#[expect(
    clippy::float_cmp,
    reason = "exact integrality test selects the int-ladder pool shape; mirrors literals.rs"
)]
fn double_instr(v: f64) -> Instr {
    if v.is_nan() {
        Instr::PushNan
    } else if v != 0.0 && v.is_finite() && v == f64::from(v as i32) {
        Instr::PushInt(v as i32)
    } else {
        Instr::PushDouble(v.to_bits())
    }
}
