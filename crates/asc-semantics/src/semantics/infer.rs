//! Value-type inference for flow narrowing, mirroring the reference
//! `ConstantEvaluator` member-reference base and coerce rules.
//!
//! Java `ConstantEvaluator.evaluate(MemberExpressionNode)`
//! (`ConstantEvaluator.java:1196-1240`) sets a member reference's base to
//! the *prototype of the base expression's type*, joining interface
//! namespaces for an interface base. When the base is conditional or
//! otherwise untypeable it inserts a coerce to Object
//! (`ConstantEvaluator.java:1198-1204`) and the reference stays dynamic.
//! This module ports the equivalent type information into the resolver's
//! flow-narrowing table (diagnostic-side only; no AST node insertion).

use super::core::Resolver;
use super::symbols::{ScopeId, ScopeKind};
use crate::type_lattice::is_any;
use asc_parser::ast::{Expr, ExprKind, SelectorKind};

impl Resolver {
    /// Declared type of `member` on the class named `class_name`, when the
    /// class has a scope in this resolver. Mirrors `node.ref.setBase(
    /// type.getPrototype())` (`ConstantEvaluator.java:1196-1240`). Fields
    /// are recorded in the class scope by `collect_var`/`record_decl`, so
    /// their declared type is available once every source has been added
    /// (the check phase runs after all `add_source` calls).
    pub(crate) fn member_decl_type(&self, class_name: &str, member: &str) -> Option<String> {
        self.scopes
            .iter()
            .enumerate()
            .find(|(_, s)| s.class_name.as_deref() == Some(class_name))
            .and_then(|(i, _)| {
                self.decl_types
                    .get(&(ScopeId(i), flex_ids::Symbol::intern(member)))
                    .cloned()
            })
            .filter(|t| !is_any(t))
    }

    /// Scope id of the innermost class enclosing `scope` (`None` at
    /// script/package level). Used to type `this.field` references the
    /// same way [`Self::member_decl_type`] types `obj.field`.
    fn enclosing_class_scope(&self, mut scope: ScopeId) -> Option<ScopeId> {
        loop {
            if self.scopes[scope.0].kind == ScopeKind::Class {
                return Some(scope);
            }
            scope = self.scopes[scope.0].parent?;
        }
    }

    /// Static type of the base of a member read (`base.name`), mirroring
    /// the reference's `type.getPrototype()` base: a `this.field`, a typed
    /// local's field, or a `new C(…).field` all carry the member's declared
    /// type. An untypeable base (conditional, call result, dynamic value)
    /// yields `None` — the reference's force-coerce-to-Object path leaves
    /// the reference dynamic.
    fn member_base_type(&self, scope: ScopeId, base: &Expr, member: &str) -> Option<String> {
        match &base.kind {
            ExprKind::This => {
                let cs = self.enclosing_class_scope(scope)?;
                let class = self.scopes[cs.0].class_name.clone()?;
                self.decl_types
                    .get(&(cs, flex_ids::Symbol::intern(member)))
                    .cloned()
                    .or_else(|| self.member_decl_type(&class, member))
                    .filter(|t| !is_any(t))
            }
            ExprKind::Ident(name) => {
                let ty = self.static_type_of(scope, name);
                if is_any(&ty) {
                    return None;
                }
                self.member_decl_type(&ty, member)
            }
            ExprKind::New { callee, .. } => match &callee.kind {
                ExprKind::Ident(name) => self.member_decl_type(name, member),
                _ => None,
            },
            _ => None,
        }
    }

    /// Infer the produced type of a value expression for flow narrowing.
    /// `new C(…)` yields `C`, a typed local yields its type, and a member
    /// read on a typed base yields the member's declared type (the
    /// reference's prototype-based member reference). Transparent
    /// wrappers (parens, box/coerce scaffolding) pass through. A
    /// conditional whose two branches infer the *same* type keeps that
    /// type; when they differ the reference forces a coerce to Object
    /// (`ConstantEvaluator.java:1198-1204`) and the result stays dynamic.
    /// Everything else is unknown (`None` — resets narrowing).
    pub(crate) fn infer_value_type(&self, scope: ScopeId, expr: &Expr) -> Option<String> {
        match &expr.kind {
            ExprKind::New { callee, .. } => match &callee.kind {
                ExprKind::Ident(name) => Some(name.to_string()),
                _ => None,
            },
            ExprKind::Ident(name) => {
                let t = self.static_type_of(scope, name);
                (!is_any(&t)).then_some(t)
            }
            ExprKind::Paren(items) if items.len() == 1 => self.infer_value_type(scope, &items[0]),
            ExprKind::Box(e) | ExprKind::ToObject(e) | ExprKind::Coerce { expr: e, .. } => {
                self.infer_value_type(scope, e)
            }
            ExprKind::Member { base, selector } => match &selector.kind {
                SelectorKind::Name(name) => self.member_base_type(scope, base, name),
                _ => None,
            },
            ExprKind::Conditional {
                then_branch,
                else_branch,
                ..
            } => {
                let then_ty = self.infer_value_type(scope, then_branch);
                let else_ty = self.infer_value_type(scope, else_branch);
                (then_ty == else_ty).then_some(then_ty).flatten()
            }
            _ => None,
        }
    }
}
