//! Numeric/string literal pools, parenthesized sequences and the
//! late `as`/`instanceof` multiname helper.

use super::super::frame::Frame;
use super::super::{EmitError, Result};
use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::op::{
    OP_APPLYTYPE, OP_POP, OP_PUSHBYTE, OP_PUSHDECIMAL, OP_PUSHDOUBLE, OP_PUSHINT, OP_PUSHNAN,
    OP_PUSHNULL, OP_PUSHSHORT, OP_PUSHUINT, OP_PUSHUNDEFINED,
};
use ash_asc_parser::ast as A;

impl super::super::Emitter<'_> {
    /// Parenthesized sequence: the reference drops leading items that are
    /// provably side-effect-free (plain locals, `this`, literals), keeping
    /// only the last value plus any effectful prefix (`(a, b, c)` emits
    /// just `getlocal c`). Anything that could invoke user code (calls,
    /// member loads via getters, `new`, assignments) still evaluates.
    pub(super) fn gen_paren_seq(&mut self, fr: &mut Frame, items: &[A::Expr]) -> Result<()> {
        if items.is_empty() {
            fr.op0(OP_PUSHUNDEFINED, 1);
        } else {
            let mut start = 0;
            while start + 1 < items.len() && Self::is_pure_seq_item(&items[start]) {
                start += 1;
            }
            for (i, it) in items.iter().enumerate().skip(start) {
                self.gen_value(fr, it)?;
                if i + 1 < items.len() {
                    fr.op0(OP_POP, -1);
                }
            }
        }
        Ok(())
    }

    /// Whether a sequence item evaluates without observable effects, so a
    /// non-final one may be dropped: literals, `this`/`super` and plain
    /// local reads. Member/qualified loads can run getters, calls/`new`
    /// run user code — those stay.
    fn is_pure_seq_item(e: &A::Expr) -> bool {
        matches!(
            &e.kind,
            A::ExprKind::Null
                | A::ExprKind::Bool(_)
                | A::ExprKind::Number(_)
                | A::ExprKind::Undefined
                | A::ExprKind::NaN
                | A::ExprKind::DecimalNaN
                | A::ExprKind::Decimal(_)
                | A::ExprKind::Str(_)
                | A::ExprKind::Ident(_)
                | A::ExprKind::This
                | A::ExprKind::Super
        )
    }
    pub(super) fn gen_number(
        &mut self,
        fr: &mut Frame,
        raw: &str,
        span: ash_asc_parser::lexer::Span,
    ) -> Result<()> {
        let raw = raw.trim();
        // `i`/`u` integer suffix forcing (`ActionBlockEmitter.java
        // :1733-1737` strip + `:1766-1778` coercion).
        let (r, force) = crate::emitter::decimal128::strip_int_suffix(raw);
        // Hex integers (`0x…`).
        if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X"))
            && let Ok(v) = u32::from_str_radix(hex, 16)
        {
            match force {
                Some(crate::emitter::decimal128::IntForce::Uint) => {
                    let i = self.pool.uint(v);
                    fr.op1(OP_PUSHUINT, i, 1);
                }
                Some(crate::emitter::decimal128::IntForce::Int) => {
                    self.gen_int_value(fr, crate::emitter::decimal128::forced_int(u128::from(v)));
                }
                None => {
                    if let Ok(signed) = i32::try_from(v) {
                        self.gen_int_value(fr, signed);
                    } else {
                        let i = self.pool.uint(v);
                        fr.op1(OP_PUSHUINT, i, 1);
                    }
                }
            }
            return Ok(());
        }
        if let Some(core) = crate::emitter::decimal128::decimal_core(r) {
            let rep = crate::emitter::decimal128::rep_for(core, false).ok_or_else(|| {
                EmitError::BadNumericLiteral {
                    raw: raw.to_string(),
                    span,
                }
            })?;
            let i = self.pool.decimal(rep);
            fr.op1(OP_PUSHDECIMAL, i, 1);
            return Ok(());
        }
        let r = crate::emitter::decimal128::strip_double_suffix(r);
        let is_float = r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E'));
        if !is_float {
            match force {
                Some(crate::emitter::decimal128::IntForce::Uint) => {
                    let mag: u128 = r.parse().map_err(|_| EmitError::BadNumericLiteral {
                        raw: raw.to_string(),
                        span,
                    })?;
                    let i = self.pool.uint(crate::emitter::decimal128::forced_uint(mag));
                    fr.op1(OP_PUSHUINT, i, 1);
                    return Ok(());
                }
                Some(crate::emitter::decimal128::IntForce::Int) => {
                    let mag: u128 = r.parse().map_err(|_| EmitError::BadNumericLiteral {
                        raw: raw.to_string(),
                        span,
                    })?;
                    self.gen_int_value(fr, crate::emitter::decimal128::forced_int(mag));
                    return Ok(());
                }
                None => {
                    if let Ok(v) = r.parse::<i32>() {
                        self.gen_int_value(fr, v);
                        return Ok(());
                    }
                    if let Ok(v) = r.parse::<u32>() {
                        let i = self.pool.uint(v);
                        fr.op1(OP_PUSHUINT, i, 1);
                        return Ok(());
                    }
                }
            }
        } else if force.is_some() {
            // Unreachable from the lexer (suffixes are integer-only
            // there); refuse rather than silently drop the force.
            return Err(EmitError::BadNumericLiteral {
                raw: raw.to_string(),
                span,
            });
        }
        match r.parse::<f64>() {
            Ok(v) => {
                self.gen_double_value(fr, v);
                Ok(())
            }
            Err(_) => Err(EmitError::BadNumericLiteral {
                raw: raw.to_string(),
                span,
            }),
        }
    }

    /// Push a `double`-typed value, mirroring `PushNumber(TYPE_double)`:
    /// `NaN` goes inline (`pushnan`); finite nonzero integral values that
    /// fit `i32` take the int ladder (`5.` → `pushbyte 5`); anything else
    /// interns in the double pool (`0.0`, fractions, infinities).
    #[expect(
        clippy::float_cmp,
        reason = "exact integrality test selects the int-ladder pool shape; an epsilon would misroute near-integral doubles"
    )]
    fn gen_double_value(&mut self, fr: &mut Frame, v: f64) {
        if v.is_nan() {
            fr.op0(OP_PUSHNAN, 1);
        } else if v != 0.0 && v.is_finite() && v == f64::from(v as i32) {
            self.gen_int_value(fr, v as i32);
        } else {
            let i = self.pool.double_bits(v.to_bits());
            fr.op1(OP_PUSHDOUBLE, i, 1);
        }
    }

    /// Push a folded negative literal (`-` applied by the parser shape):
    /// integral values in `i32` range take the int path (wrapping),
    /// anything else the double path. `true` when folded.
    pub(in crate::emitter) fn gen_negated_number(&mut self, fr: &mut Frame, raw: &str) -> bool {
        // `i`/`u` suffixes force the magnitude kind first; the
        // fold then negates like a plain literal (documented
        // port folding choice, slice 37).
        let raw = raw.trim();
        let (r, _force) = crate::emitter::decimal128::strip_int_suffix(raw);
        if let Some(hex) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X")) {
            if let Ok(v) = u32::from_str_radix(hex, 16) {
                let neg = -(i64::from(v));
                if let Ok(signed) = i32::try_from(neg) {
                    self.gen_int_value(fr, signed);
                    return true;
                }
                let f = neg as f64;
                self.gen_double_value(fr, f);
                return true;
            }
            return false;
        }
        if let Some(core) = crate::emitter::decimal128::decimal_core(r) {
            if let Some(rep) = crate::emitter::decimal128::rep_for(core, true) {
                let i = self.pool.decimal(rep);
                fr.op1(OP_PUSHDECIMAL, i, 1);
                return true;
            }
            return false;
        }
        let r = crate::emitter::decimal128::strip_double_suffix(r);
        let is_float = r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E'));
        if !is_float && let Ok(v) = r.parse::<i64>() {
            let neg = v.wrapping_neg();
            if let Ok(signed) = i32::try_from(neg) {
                self.gen_int_value(fr, signed);
                return true;
            }
        }
        if let Ok(v) = r.parse::<f64>() {
            self.gen_double_value(fr, -v);
            return true;
        }
        false
    }

    /// Push a signed 32-bit int on the `PushNumber` ladder: the
    /// signed-byte range goes inline (`pushbyte`, wrapped), the short
    /// range as `pushshort` (wrapped full-`u32` LEB128 — `-300` →
    /// `pushshort 4294966996`), anything wider interns in the int pool
    /// (`pushint`).
    pub(super) fn gen_int_value(&mut self, fr: &mut Frame, v: i32) {
        if (-128..128).contains(&v) {
            fr.dbg_before_op(OP_PUSHBYTE);
            fr.asm.u8(OP_PUSHBYTE);
            fr.asm.u8(v as u8);
            fr.sd(1);
            return;
        }
        if (-32_768..32_768).contains(&v) {
            fr.dbg_before_op(OP_PUSHSHORT);
            fr.asm.u8(OP_PUSHSHORT);
            fr.asm.u30(v as u32);
            fr.sd(1);
            return;
        }
        let i = self.pool.int(v);
        fr.op1(OP_PUSHINT, i, 1);
    }

    /// Push the *value* of a type multiname (for `applytype`/`construct`/
    /// `instanceof`): `QName` → unfolded `getlex`, `TypeName` → rebuild +
    /// `applytype`. Index 0 (`*`) folds to `pushnull` — the reference
    /// passes `null` as the `Vector.<*>` type argument. A `Vector` QName
    /// (the `TypeName` base `type_to_mn` interns) re-resolves through
    /// the scope set at evaluation time, like every other type name
    /// the reference looks up by name.
    pub(in crate::emitter) fn gen_multiname_value(
        &mut self,
        fr: &mut Frame,
        mn_idx: u32,
    ) -> Result<()> {
        if mn_idx == 0 {
            fr.op0(OP_PUSHNULL, 1);
            return Ok(());
        }
        if let Some(Multiname::QName { ns, name }) = self.pool.multinames.get(mn_idx as usize)
            && self
                .pool
                .namespaces
                .get(*ns as usize)
                .is_some_and(|(kind, uri)| {
                    *kind == ash_abc_core::constant_pool::C_PACKAGE_NS
                        && self
                            .pool
                            .strings
                            .get(*uri as usize)
                            .is_some_and(|s| s == b"__AS3__.vec")
                })
            && self
                .pool
                .strings
                .get(*name as usize)
                .is_some_and(|s| s == b"Vector")
        {
            let vec = self.vector_callee_mn();
            Self::emit_getlex(fr, vec);
            return Ok(());
        }
        let mn = self
            .pool
            .multinames
            .get(mn_idx as usize)
            .cloned()
            .ok_or(EmitError::BadTypenameIndex { index: mn_idx })?;
        if let Multiname::TypeName { name, params } = mn {
            self.gen_multiname_value(fr, name)?;
            for p in &params {
                self.gen_multiname_value(fr, *p)?;
            }
            fr.op1(OP_APPLYTYPE, params.len() as u32, -(params.len() as i32));
        } else {
            Self::emit_getlex(fr, mn_idx);
        }
        Ok(())
    }
}
