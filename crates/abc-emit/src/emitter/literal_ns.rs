//! String-literal-qualified names (`"uri"::name`): a
//! plain-`Namespace(uri)` QName instead of a `PackageNamespace` one.
//!
//! Java's `FlowAnalyzer` builds the reference from the literal
//! qualifier (`FlowAnalyzer.java:323-327`), and the emitter records
//! the namespace as a plain `ConstantNamespace` unless the namespace
//! value carries the package flag
//! (`ActionBlockEmitter.java:583-605`); hand-built `NamespaceValue`s
//! from `AbstractSyntaxTreeUtil.generateResolvedIdentifier`
//! (`AbstractSyntaxTreeUtil.java:922-937`) never set it. Split out of
//! `e4x.rs`/`calls.rs` to keep those files under the line cap.

use super::Result;
use super::frame::Frame;
use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::op::{OP_CALLPROPERTY, OP_CONSTRUCTPROP, OP_FINDPROPSTRICT};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Multiname for a string-literal-qualified name (`"uri"::name`).
    /// `None` for computed/`*` names, which keep their runtime shapes.
    pub(super) fn literal_ns_qname(&mut self, q: &A::Qualified) -> Option<u32> {
        if q.computed.is_some() {
            return None;
        }
        let name = q.name.as_deref()?;
        let Some(A::ExprKind::Str(uri)) = q.qualifier.as_deref().map(|x| &x.kind) else {
            return None;
        };
        if q.is_attr {
            let n = self.pool.string(name);
            let s = self.pool.string(uri);
            let ns = self
                .pool
                .namespace(ash_abc_core::constant_pool::C_NAMESPACE, s);
            Some(self.pool.multiname(Multiname::QNameA { ns, name: n }))
        } else {
            Some(self.pool.qname_plain_ns(uri, name))
        }
    }

    /// `"uri"::name(…)`: scope search + `callproperty` on the
    /// plain-`Namespace(uri)` QName. `Ok(true)` when handled.
    pub(super) fn try_gen_literal_call(
        &mut self,
        fr: &mut Frame,
        callee: &A::Expr,
        args: &[A::Expr],
    ) -> Result<bool> {
        let A::ExprKind::Qualified(q) = &callee.kind else {
            return Ok(false);
        };
        let Some(mn) = self.literal_ns_qname(q) else {
            return Ok(false);
        };
        fr.op1(OP_FINDPROPSTRICT, mn, 1);
        for a in args {
            self.gen_value(fr, a)?;
        }
        let n = args.len() as u32;
        fr.op2(OP_CALLPROPERTY, mn, n, -(n as i32));
        Ok(true)
    }

    /// `new "uri"::C(…)`: scope search + `constructprop` on the
    /// plain-`Namespace(uri)` QName (the generated-document-class
    /// form of a `generateResolvedIdentifier` constructor).
    /// `Ok(true)` when handled.
    pub(super) fn try_gen_new_literal_expr(
        &mut self,
        fr: &mut Frame,
        callee: &A::Expr,
        args: &[A::Expr],
    ) -> Result<bool> {
        let A::ExprKind::Qualified(q) = &callee.kind else {
            return Ok(false);
        };
        let Some(mn) = self.literal_ns_qname(q) else {
            return Ok(false);
        };
        fr.op1(OP_FINDPROPSTRICT, mn, 1);
        for a in args {
            self.gen_value(fr, a)?;
        }
        let n = args.len() as u32;
        fr.op2(OP_CONSTRUCTPROP, mn, n, -(n as i32));
        Ok(true)
    }

    pub(super) fn gen_namespace_value(
        &mut self,
        fr: &mut Frame,
        value: Option<&A::Expr>,
    ) -> Result<()> {
        let qn = self.qname_public("Namespace");
        fr.op1(OP_FINDPROPSTRICT, qn, 1);
        match value {
            Some(e) => {
                self.gen_value(fr, e)?;
                fr.op2(OP_CONSTRUCTPROP, qn, 1, -1);
            }
            None => {
                fr.op2(OP_CONSTRUCTPROP, qn, 0, 0);
            }
        }
        Ok(())
    }
}
