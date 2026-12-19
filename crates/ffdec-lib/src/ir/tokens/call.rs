// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 tokens for call/construct/super/member families.

use genco::quote;
use genco::tokens::static_literal;
use genco_as3::{CallItem, GroupItem, NewExpressionItem, Tokens};

use super::super::names::PrintCtx;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit};
use super::expr::{expr_tokens, try_tokens};
use super::group_if;
use super::ops::string_literal;

fn arg_tokens(ctx: &PrintCtx, args: &[ExprRef]) -> Vec<Tokens> {
    args.iter().map(|arg| expr_tokens(ctx, arg)).collect()
}

/// A property/method base: parenthesised when it is not primary
/// (or an integer literal, `1.x` is not `(1).x`).
fn base_tokens(ctx: &PrintCtx, base: &ExprRef) -> Tokens {
    let wrap = shape::wraps(base, Prec::Primary, WrapSide::Operand)
        || matches!(base.kind, ExprKind::Lit(Lit::Int(..)));
    group_if(wrap, expr_tokens(ctx, base))
}

/// `§§name(args)` pseudo-call used for opcodes with no AS3 form.
fn pseudo_call(name: &'static str, args: &[Tokens]) -> Tokens {
    CallItem::tokens(&quote!($(static_literal(name))), args)
}

/// `prefix.expr` when a prefix namespace expression exists.
fn with_prefix(ctx: &PrintCtx, prefix: Option<&ExprRef>, tail: Tokens) -> Tokens {
    match prefix {
        Some(prefix) => {
            let prefix_t = expr_tokens(ctx, prefix);
            quote!($prefix_t.$tail)
        }
        None => tail,
    }
}

pub(super) fn call_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            let wrap = shape::precedence(callee) > Prec::Primary
                || matches!(callee.kind, ExprKind::FunctionRef { .. });
            let callee_t = group_if(wrap, expr_tokens(ctx, callee));
            CallItem::tokens(&callee_t, &arg_tokens(ctx, args))
        }
        ExprKind::CallMethod {
            receiver,
            method,
            args,
        } => {
            let callee = quote!($(base_tokens(ctx, receiver)).$(&**method));
            CallItem::tokens(&callee, &arg_tokens(ctx, args))
        }
        ExprKind::New { callee, args } => new_tokens(ctx, callee, args),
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
            let name_t = expr_tokens(ctx, name);
            let arg = match ns_prefix {
                Some(prefix) if !prefix.is_empty() => {
                    quote!($(string_literal(prefix)) + $(string_literal(".")) + $name_t)
                }
                _ => name_t,
            };
            GroupItem::tokens(&CallItem::tokens(&func, &[arg]))
        }
        ExprKind::SuperMember { prefix, name } => {
            let member = quote!(super.$(expr_tokens(ctx, name)));
            with_prefix(ctx, prefix.as_ref(), member)
        }
        ExprKind::SuperCall { prefix, name, args } => {
            let callee = quote!(super.$(expr_tokens(ctx, name)));
            let call = CallItem::tokens(&callee, &arg_tokens(ctx, args));
            with_prefix(ctx, prefix.as_ref(), call)
        }
        ExprKind::SuperConstruct { prefix, args } => {
            let call = CallItem::tokens(&quote!(super), &arg_tokens(ctx, args));
            with_prefix(ctx, prefix.as_ref(), call)
        }
        ExprKind::FindProperty { name } => pseudo_call("§§findproperty", &[expr_tokens(ctx, name)]),
        ExprKind::Delete { target } => quote!(delete $(expr_tokens(ctx, target))),
        ExprKind::ApplyType { object, params } => {
            let object_t = expr_tokens(ctx, object);
            if params.is_empty() {
                return object_t;
            }
            let types: Vec<Tokens> = params
                .iter()
                .map(|param| match &param.kind {
                    ExprKind::Lit(Lit::Null) => quote!(*),
                    _ => expr_tokens(ctx, param),
                })
                .collect();
            quote!($object_t.<$(for ty in types join (, ) => $ty)>)
        }
        ExprKind::Descendants { object, name } => {
            quote!($(base_tokens(ctx, object))..$(expr_tokens(ctx, name)))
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
                pseudo_call(name, &[expr_tokens(ctx, index), expr_tokens(ctx, obj)])
            },
            |local| expr_tokens(ctx, local),
        ),
        ExprKind::HasNext { obj, index } => {
            let operand = |value: &Option<ExprRef>| {
                value
                    .as_ref()
                    .map_or_else(|| quote!(null), |v| try_tokens(ctx, v, "", false))
            };
            pseudo_call("§§hasnext", &[operand(obj), operand(index)])
        }
        ExprKind::CheckFilter { object } => {
            pseudo_call("§§checkfilter", &[expr_tokens(ctx, object)])
        }
        _ => Tokens::new(),
    }
}

fn new_tokens(ctx: &PrintCtx, callee: &ExprRef, args: &[ExprRef]) -> Tokens {
    let callee_t = expr_tokens(ctx, callee);
    if matches!(callee.kind, ExprKind::FunctionRef { .. }) {
        return quote!(new $callee_t);
    }
    let callee_is_call = matches!(
        callee.kind,
        ExprKind::Call { .. } | ExprKind::CallMethod { .. } | ExprKind::SuperCall { .. }
    );
    let wrap = !matches!(callee.kind, ExprKind::GetDefByName { .. })
        && (shape::precedence(callee) > Prec::Primary || callee_is_call);
    NewExpressionItem::tokens(&group_if(wrap, callee_t), &arg_tokens(ctx, args))
}
