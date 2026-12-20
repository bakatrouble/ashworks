// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tokens for call/construct/super/member families.

use genco::quote;
use genco::tokens::static_literal;

use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit};
use super::printer::Printer;
use super::syntax::{Syntax, Toks};

impl<S: Syntax> Printer<'_, S> {
    fn args(&self, args: &[ExprRef]) -> Vec<Toks<S>> {
        args.iter().map(|arg| self.expr(arg)).collect()
    }

    /// A property/method base: parenthesised when it is not primary
    /// (or an integer literal, `1.x` is not `(1).x`).
    fn base(&self, base: &ExprRef) -> Toks<S> {
        let wrap = shape::wraps(base, Prec::Primary, WrapSide::Operand)
            || matches!(base.kind, ExprKind::Lit(Lit::Int(..)));
        Self::group_if(wrap, self.expr(base))
    }

    /// E4X filtered descendants: `object.(predicate)`.
    pub(super) fn filter(&self, object: &ExprRef, predicate: &ExprRef) -> Toks<S> {
        let object_t = self.expr(object);
        let predicate_t = self.expr(predicate);
        quote!($object_t.($predicate_t))
    }

    /// `§§name(args)` pseudo-call used for opcodes with no AS form.
    pub(super) fn pseudo_call(name: &'static str, args: &[Toks<S>]) -> Toks<S> {
        S::call(&quote!($(static_literal(name))), args)
    }

    /// `prefix.tail` when a prefix namespace expression exists.
    fn with_prefix(&self, prefix: Option<&ExprRef>, tail: Toks<S>) -> Toks<S> {
        match prefix {
            Some(prefix) => quote!($(self.expr(prefix)).$tail),
            None => tail,
        }
    }

    pub(super) fn call_family(&self, expr: &ExprRef) -> Toks<S> {
        match &expr.kind {
            ExprKind::Call { callee, args, .. } => {
                let wrap = shape::precedence(callee) > Prec::Primary
                    || matches!(callee.kind, ExprKind::FunctionRef { .. });
                let callee_t = Self::group_if(wrap, self.expr(callee));
                S::call(&callee_t, &self.args(args))
            }
            ExprKind::CallMethod {
                receiver,
                method,
                args,
            } => {
                let callee = quote!($(self.base(receiver)).$(&**method));
                S::call(&callee, &self.args(args))
            }
            ExprKind::New { callee, args } => self.new_expr(callee, args),
            ExprKind::GetDefByName {
                qualified,
                ns_prefix,
                name,
            } => {
                let func = if *qualified {
                    quote!(flash.utils.getDefinitionByName)
                } else {
                    quote!(getDefinitionByName)
                };
                let name_t = self.expr(name);
                let arg = match ns_prefix {
                    Some(prefix) if !prefix.is_empty() => {
                        quote!($(Self::string_literal(prefix)) + $(Self::string_literal(".")) + $name_t)
                    }
                    _ => name_t,
                };
                S::group(&S::call(&func, &[arg]))
            }
            ExprKind::SuperMember { prefix, name } => {
                let member = quote!(super.$(self.expr(name)));
                self.with_prefix(prefix.as_ref(), member)
            }
            ExprKind::SuperCall { prefix, name, args } => {
                let callee = quote!(super.$(self.expr(name)));
                let call = S::call(&callee, &self.args(args));
                self.with_prefix(prefix.as_ref(), call)
            }
            ExprKind::SuperConstruct { prefix, args } => {
                let call = S::call(&quote!(super), &self.args(args));
                self.with_prefix(prefix.as_ref(), call)
            }
            ExprKind::FindProperty { name } => {
                Self::pseudo_call("§§findproperty", &[self.expr(name)])
            }
            ExprKind::Delete { target } => quote!(delete $(self.expr(target))),
            ExprKind::ApplyType { object, params } => self.apply_type(object, params),
            ExprKind::Descendants { object, name } => {
                quote!($(self.base(object))..$(self.expr(name)))
            }
            ExprKind::Next {
                value,
                index,
                obj,
                local_reg,
            } => local_reg.as_ref().map_or_else(
                || {
                    let name = if *value {
                        "§§nextvalue"
                    } else {
                        "§§nextname"
                    };
                    Self::pseudo_call(name, &[self.expr(index), self.expr(obj)])
                },
                |local| self.expr(local),
            ),
            ExprKind::HasNext { obj, index } => {
                let operand = |value: &Option<ExprRef>| {
                    value
                        .as_ref()
                        .map_or_else(|| quote!(null), |v| self.try_expr(v, "", false))
                };
                Self::pseudo_call("§§hasnext", &[operand(obj), operand(index)])
            }
            ExprKind::CheckFilter { object } => {
                Self::pseudo_call("§§checkfilter", &[self.expr(object)])
            }
            _ => Toks::new(),
        }
    }

    fn apply_type(&self, object: &ExprRef, params: &[ExprRef]) -> Toks<S> {
        let object_t = self.expr(object);
        if params.is_empty() {
            return object_t;
        }
        let types: Vec<Toks<S>> = params
            .iter()
            .map(|param| match &param.kind {
                ExprKind::Lit(Lit::Null) => quote!(*),
                _ => self.expr(param),
            })
            .collect();
        quote!($object_t.<$(for ty in types join (, ) => $ty)>)
    }

    fn new_expr(&self, callee: &ExprRef, args: &[ExprRef]) -> Toks<S> {
        let callee_t = self.expr(callee);
        if matches!(callee.kind, ExprKind::FunctionRef { .. }) {
            return quote!(new $callee_t);
        }
        let callee_is_call = matches!(
            callee.kind,
            ExprKind::Call { .. } | ExprKind::CallMethod { .. } | ExprKind::SuperCall { .. }
        );
        let wrap = !matches!(callee.kind, ExprKind::GetDefByName { .. })
            && (shape::precedence(callee) > Prec::Primary || callee_is_call);
        S::new_expr(&Self::group_if(wrap, callee_t), &self.args(args))
    }
}
