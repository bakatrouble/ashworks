//! Namespace-qualified call shapes (`ns::name(…)`, `base.ns::name(…)`):
//! `RTQName` holder search with a dup-spilled receiver, then `call`.
//! Statement position pops the result before the receiver temp is killed
//! (the reference temp-scope exit order).

use super::Result;
use super::frame::Frame;
use ash_abc_core::op::{
    OP_CALL, OP_CALLPROPERTY, OP_DUP, OP_FINDPROPSTRICT, OP_GETPROPERTY, OP_KILL, OP_POP,
};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Bare `ns::name(…)` call: namespace value, holder search with the
    /// holder dup-spilled as the receiver, namespace value again,
    /// `RTQName` load, then `call` on the reloaded holder. Returns the
    /// receiver temp (still live; the caller kills it).
    fn emit_qualified_bare_call(
        &mut self,
        fr: &mut Frame,
        q: &A::Qualified,
        qual: &str,
        args: &[A::Expr],
    ) -> Result<u32> {
        self.emit_ns_value(fr, qual);
        let rtq = self.rtq_name_mn(q);
        fr.op1(OP_FINDPROPSTRICT, rtq, 0); // pops the namespace, pushes the holder
        fr.op0(OP_DUP, 1);
        let t = fr.tmp();
        fr.setlocal(t);
        self.emit_ns_value(fr, qual);
        fr.op1(OP_GETPROPERTY, rtq, -1);
        fr.getlocal(t);
        for a in args {
            self.gen_value(fr, a)?;
        }
        let n = args.len() as u32;
        fr.op1(OP_CALL, n, -(n as i32) - 1);
        Ok(t)
    }

    /// `base.ns::name(…)` call shape (see [`Self::emit_qualified_bare_call`]).
    pub(super) fn emit_qualified_member_call(
        &mut self,
        fr: &mut Frame,
        base: &A::Expr,
        q: &A::Qualified,
        qual: &str,
        args: &[A::Expr],
    ) -> Result<u32> {
        self.gen_value(fr, base)?;
        fr.op0(OP_DUP, 1);
        let t = fr.tmp();
        fr.setlocal(t);
        self.emit_ns_value(fr, qual);
        let rtq = self.rtq_name_mn(q);
        fr.op1(OP_GETPROPERTY, rtq, -1);
        fr.getlocal(t);
        for a in args {
            self.gen_value(fr, a)?;
        }
        let n = args.len() as u32;
        fr.op1(OP_CALL, n, -(n as i32) - 1);
        Ok(t)
    }

    /// Kill a qualified-call receiver temp and release its register.
    pub(super) fn kill_call_temp(fr: &mut Frame, t: u32) {
        fr.asm.u8(OP_KILL);
        fr.asm.u30(t);
        fr.free_tmp(t);
    }

    pub(super) fn gen_qualified_bare_call(
        &mut self,
        fr: &mut Frame,
        q: &A::Qualified,
        qual: &str,
        args: &[A::Expr],
    ) -> Result<()> {
        let t = self.emit_qualified_bare_call(fr, q, qual, args)?;
        Self::kill_call_temp(fr, t);
        Ok(())
    }

    /// Bare `NS::name(…)` on a class-body namespace definition:
    /// `this`-receiver `callproperty` in the definition's namespace.
    /// `Ok(false)` when the qualifier is not a class definition.
    pub(super) fn try_gen_class_def_bare_call(
        &mut self,
        fr: &mut Frame,
        q: &A::Qualified,
        args: &[A::Expr],
    ) -> Result<bool> {
        if !self.is_class_def_qualifier(fr, q) {
            return Ok(false);
        }
        fr.getlocal(0);
        for a in args {
            self.gen_value(fr, a)?;
        }
        let mn = self.qualified_mn(fr, q);
        let n = args.len() as u32;
        fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32));
        Ok(true)
    }

    /// Whether `callee` is a call through a known namespace qualifier
    /// (bare `ns::name(…)` or `base.ns::name(…)`).
    pub(super) fn is_qualified_ns_call(&self, fr: &Frame, callee: &A::Expr) -> bool {
        match &callee.kind {
            A::ExprKind::Qualified(q) => self.bare_ns_qualifier(fr, q).is_some(),
            A::ExprKind::Member { selector, .. } => {
                matches!(&selector.kind, A::SelectorKind::Qualified(q) if self.bare_ns_qualifier(fr, q).is_some())
            }
            _ => false,
        }
    }

    /// Statement-position qualified call: result popped before the
    /// receiver temp is killed (the reference temp-scope exit order).
    pub(super) fn gen_qualified_call_stmt(
        &mut self,
        fr: &mut Frame,
        callee: &A::Expr,
        args: &[A::Expr],
    ) -> Result<()> {
        let t = match &callee.kind {
            A::ExprKind::Qualified(q) => {
                let qual = self.bare_ns_qualifier(fr, q).unwrap_or_default();
                self.emit_qualified_bare_call(fr, q, &qual, args)?
            }
            A::ExprKind::Member { base, selector } => {
                let A::SelectorKind::Qualified(q) = &selector.kind else {
                    return Err(super::EmitError::NotQualifiedCall { span: callee.span });
                };
                let qual = self.bare_ns_qualifier(fr, q).unwrap_or_default();
                self.emit_qualified_member_call(fr, base, q, &qual, args)?
            }
            _ => return Err(super::EmitError::NotQualifiedCall { span: callee.span }),
        };
        fr.op0(OP_POP, -1);
        Self::kill_call_temp(fr, t);
        Ok(())
    }
}
