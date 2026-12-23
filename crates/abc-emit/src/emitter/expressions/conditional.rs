//! Ternary conditionals in value position with common-type branch
//! conversions.

use super::super::Result;
use super::super::cond::{Polarity, classify_ternary};
use super::super::frame::Frame;
use ash_abc_core::op::OP_IFFALSE;
use ash_asc_parser::ast as A;
use ash_asc_parser::lexer::Span;

impl super::super::Emitter<'_> {
    /// Generate a value under a carried expected type (consumed by a
    /// top-level ternary for its branch conversions); the caller's
    /// previous expectation is restored afterwards.
    pub(in crate::emitter) fn gen_value_expected(
        &mut self,
        fr: &mut Frame,
        e: &A::Expr,
        ty: Option<A::TypeRef>,
    ) -> Result<()> {
        let saved = std::mem::replace(&mut fr.expected_ty, ty);
        let r = self.gen_value(fr, e);
        fr.expected_ty = saved;
        r
    }

    /// The `*` (any) type expression used as the expected type in
    /// contexts the reference types as untyped (compound assignment
    /// right-hand sides, binary operands).
    pub(in crate::emitter) fn star_ty(e: &A::Expr) -> A::TypeRef {
        A::TypeRef::simple("*".to_string(), e.span)
    }

    /// Ternary conditional in value position. Parenthesized comparison
    /// conditions fuse into one negated branch (reference `If`); other
    /// conditions evaluate as a value and branch `iffalse`. Each branch
    /// converts to the result type: the carried expected type when the
    /// caller supplied one (plain assignment/var targets, `*` for
    /// compound-assignment and operand contexts), else the common
    /// branch type. The enclosing context adds its own store conversion,
    /// so there is no join convert — a nested ternary as a branch needs
    /// no extra coercion when its type already matches.
    pub(super) fn gen_conditional_value(
        &mut self,
        fr: &mut Frame,
        cond: &A::Expr,
        then_branch: &A::Expr,
        else_branch: &A::Expr,
    ) -> Result<()> {
        let common = match fr.expected_ty.take() {
            Some(ty) => ty,
            None => self.conditional_result_type(fr, then_branch, else_branch, cond.span),
        };
        let l_else = fr.asm.label();
        let l_end = fr.asm.label();
        if let Some(cmp) = classify_ternary(cond, Polarity::Negated) {
            self.gen_fused_branch(fr, &cmp, l_else)?;
        } else {
            self.gen_test_value(fr, cond)?;
            fr.br(OP_IFFALSE, l_else);
        }
        // Both fork paths start with the condition consumed: restore the
        // tracker at the else label (the linear depth would otherwise
        // stack the else value atop the then value, leaking +1 per
        // ternary into the epilogue as a dead `pop`).
        let fork_depth = fr.cur_depth;
        self.gen_value(fr, then_branch)?;
        self.convert_branch(fr, then_branch, &common);
        fr.jump(l_end);
        fr.asm.bind(l_else);
        fr.cur_depth = fork_depth;
        self.gen_value(fr, else_branch)?;
        self.convert_branch(fr, else_branch, &common);
        fr.asm.bind(l_end);
        Ok(())
    }

    /// Convert one ternary branch to the common type — skipped when the
    /// branch is itself a ternary of the same type (its own branches
    /// already converted; the reference emits no redundant coercion).
    /// Plain locals and literals always convert (`c ? x: 1` with `x:int`
    /// still emits `getlocal; convert_i`).
    fn convert_branch(&mut self, fr: &mut Frame, branch: &A::Expr, common: &A::TypeRef) {
        // Unwrap a single-element parenthesization so that a parenthesized
        // ternary is treated like the ternary itself.
        let branch = match &branch.kind {
            A::ExprKind::Paren(items) if items.len() == 1 => &items[0],
            _ => branch,
        };
        if let A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } = &branch.kind
        {
            let inner = self.conditional_result_type(fr, then_branch, else_branch, cond.span);
            if inner.same_head_and_arguments(common) {
                return;
            }
        }
        self.convert_to_type(fr, common);
    }

    /// Common result type of a value ternary, mirroring the reference
    /// `ConditionalExpressionNode` type rule: identical branch types win,
    /// mixed numerics (`int`/`uint`/`Number`) promote to `Number`,
    /// `null` takes the other branch, anything else (or unknown) is `*`.
    fn conditional_result_type(
        &self,
        fr: &Frame,
        then_branch: &A::Expr,
        else_branch: &A::Expr,
        span: Span,
    ) -> A::TypeRef {
        let t = self.branch_type_name(fr, then_branch);
        let e = self.branch_type_name(fr, else_branch);
        let base = match (t.as_deref(), e.as_deref()) {
            (Some(a), Some(b)) if a == b => a.to_string(),
            (Some("Null"), Some(b)) | (Some(b), Some("Null")) => b.to_string(),
            (Some(a), Some(b)) if Self::is_numeric_name(a) && Self::is_numeric_name(b) => {
                "Number".to_string()
            }
            _ => "*".to_string(),
        };
        A::TypeRef::simple(base, span)
    }

    /// Syntactic value type of one ternary branch: literals by shape
    /// (integral numbers are `int`, floats `Number`), declared locals by
    /// their `local_types` entry, anything else unknown (`None` → `*`).
    pub(in crate::emitter) fn branch_type_name(&self, fr: &Frame, e: &A::Expr) -> Option<String> {
        match &e.kind {
            A::ExprKind::Null => Some("Null".to_string()),
            A::ExprKind::Bool(_) => Some("Boolean".to_string()),
            A::ExprKind::Str(_) => Some("String".to_string()),
            A::ExprKind::Number(raw) => {
                let r = raw.trim();
                if r.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
                    Some("Number".to_string())
                } else if r.parse::<i32>().is_ok() {
                    // Decimal or wrapped-negative `int` ladder shape.
                    Some("int".to_string())
                } else if r.parse::<u32>().is_ok() {
                    Some("uint".to_string())
                } else {
                    Some("Number".to_string())
                }
            }
            A::ExprKind::Call { callee, .. } => match &callee.kind {
                // Conversion calls (`String(x)`, `Number(x)`, …) type
                // the branch as the converted type.
                A::ExprKind::Ident(name)
                    if matches!(
                        name.as_str(),
                        "String"
                            | "Number"
                            | "Boolean"
                            | "int"
                            | "uint"
                            | "Object"
                            | "Array"
                            | "Class"
                            | "Function"
                            | "Date"
                            | "RegExp"
                            | "Error"
                    ) =>
                {
                    Some(name.to_string())
                }
                _ => None,
            },
            A::ExprKind::Ident(name) => {
                // Ident facts first for local-site bindings (S2);
                // other sites keep the frame derivation.
                let head = match self.fact_for(e.id) {
                    Some(fact)
                        if matches!(
                            fact.site,
                            ash_asc_semantics::typed::IdentSite::Local
                                | ash_asc_semantics::typed::IdentSite::Param
                                | ash_asc_semantics::typed::IdentSite::Activation
                                | ash_asc_semantics::typed::IdentSite::Catch
                        ) =>
                    {
                        fact.declared.as_ref().map(A::TypeRef::head)
                    }
                    _ => fr.local_types.get(name).map(A::TypeRef::head),
                };
                self.trace_recv(super::super::RecvLookup {
                    node: e.id,
                    name: name.as_str().to_string(),
                    kind: super::super::RecvKind::Branch,
                    declared: head.clone(),
                    is_function: false,
                });
                head
            }
            A::ExprKind::Conditional {
                cond: _,
                then_branch,
                else_branch,
            } => {
                // Nested ternaries: reuse the inner common type when both
                // sides agree, else `*` (avoids deep recursion).
                let t = self.branch_type_name(fr, then_branch);
                let e = self.branch_type_name(fr, else_branch);
                match (t, e) {
                    (Some(a), Some(b)) if a == b => Some(a),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Whether a branch type name is a numeric (`int`/`uint`/`Number`).
    fn is_numeric_name(name: &str) -> bool {
        matches!(name, "int" | "uint" | "Number")
    }
}
