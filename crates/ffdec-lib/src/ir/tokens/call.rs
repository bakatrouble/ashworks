// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token emission for call/construct/super/member families.

use genco::quote;
use genco::tokens::static_literal;
use genco_as3::{CallItem, GroupItem, NewExpressionItem, Tokens};

use super::super::names::PrintCtx;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit};
use super::expr::{emit_expr, emit_try};
use super::ops::string_literal;

fn arg_tokens(ctx: &PrintCtx, args: &[ExprRef]) -> Vec<Tokens> {
    args.iter()
        .map(|arg| {
            let mut tokens = Tokens::new();
            emit_expr(ctx, arg, &mut tokens);
            tokens
        })
        .collect()
}

fn expr_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    let mut tokens = Tokens::new();
    emit_expr(ctx, expr, &mut tokens);
    tokens
}

fn try_expr_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    let mut tokens = Tokens::new();
    emit_try(ctx, expr, "", false, &mut tokens);
    tokens
}

fn base_tokens(ctx: &PrintCtx, base: &ExprRef) -> Tokens {
    let inner = expr_tokens(ctx, base);
    let is_int = matches!(base.kind, ExprKind::Lit(Lit::Int(..)));
    let wrap = shape::wraps(base, Prec::Primary, WrapSide::Operand) || is_int;
    if wrap {
        GroupItem::tokens(&inner)
    } else {
        inner
    }
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "call-family token emitter kept whole"
)]
pub(super) fn emit_call(ctx: &PrintCtx, expr: &ExprRef, out: &mut Tokens) {
    let result: Tokens = match &expr.kind {
        ExprKind::Call { callee, args } => {
            let is_new_fn = matches!(callee.kind, ExprKind::FunctionRef { .. });
            let wrap = shape::precedence(callee) > Prec::Primary || is_new_fn;
            let mut callee_t = expr_tokens(ctx, callee);
            if wrap {
                callee_t = GroupItem::tokens(&callee_t);
            }
            let args_t = arg_tokens(ctx, args);
            CallItem::tokens(&callee_t, &args_t)
        }
        ExprKind::CallMethod {
            receiver,
            method,
            args,
        } => {
            let base = base_tokens(ctx, receiver);
            let method_text: &str = method;
            let callee: Tokens = quote!($(&base).$method_text);
            let args_t = arg_tokens(ctx, args);
            CallItem::tokens(&callee, &args_t)
        }
        ExprKind::New { callee, args } => {
            let mut callee_t = expr_tokens(ctx, callee);
            if matches!(callee.kind, ExprKind::FunctionRef { .. }) {
                quote!(new $(&callee_t))
            } else {
                let callee_is_call = matches!(
                    callee.kind,
                    ExprKind::Call { .. }
                        | ExprKind::CallMethod { .. }
                        | ExprKind::SuperCall { .. }
                );
                let wrap = if matches!(callee.kind, ExprKind::GetDefByName { .. }) {
                    false
                } else {
                    shape::precedence(callee) > Prec::Primary || callee_is_call
                };
                if wrap {
                    callee_t = GroupItem::tokens(&callee_t);
                }
                let args_t = arg_tokens(ctx, args);
                NewExpressionItem::tokens(&callee_t, &args_t)
            }
        }
        ExprKind::GetDefByName {
            qualified,
            ns_prefix,
            name,
        } => {
            let func: Tokens = if *qualified {
                quote!(flash.utils.getDefinitionByName)
            } else {
                quote!(getDefinitionByName)
            };
            let name_t = expr_tokens(ctx, name);
            let arg: Tokens = if let Some(prefix) = ns_prefix
                && !prefix.is_empty()
            {
                let prefix_lit = string_literal(prefix);
                let dot_lit = string_literal(".");
                quote!($(&prefix_lit) + $(&dot_lit) + $(&name_t))
            } else {
                name_t
            };
            let call = CallItem::tokens(&func, &[arg]);
            GroupItem::tokens(&call)
        }
        ExprKind::SuperMember { prefix, name } => {
            let name_t = expr_tokens(ctx, name);
            let member: Tokens = quote!(super.$(&name_t));
            if let Some(p) = prefix {
                let prefix_t = expr_tokens(ctx, p);
                quote!($(&prefix_t).$(&member))
            } else {
                member
            }
        }
        ExprKind::SuperCall { prefix, name, args } => {
            let name_t = expr_tokens(ctx, name);
            let callee: Tokens = quote!(super.$(&name_t));
            let args_t = arg_tokens(ctx, args);
            let call = CallItem::tokens(&callee, &args_t);
            if let Some(p) = prefix {
                let prefix_t = expr_tokens(ctx, p);
                quote!($(&prefix_t).$(&call))
            } else {
                call
            }
        }
        ExprKind::SuperConstruct { prefix, args } => {
            let callee: Tokens = quote!(super);
            let args_t = arg_tokens(ctx, args);
            let call = CallItem::tokens(&callee, &args_t);
            if let Some(p) = prefix {
                let prefix_t = expr_tokens(ctx, p);
                quote!($(&prefix_t).$(&call))
            } else {
                call
            }
        }
        ExprKind::FindProperty { name } => {
            let name_t = expr_tokens(ctx, name);
            let callee: Tokens = quote!($(static_literal("§§findproperty")));
            CallItem::tokens(&callee, &[name_t])
        }
        ExprKind::Delete { target } => {
            let target_t = expr_tokens(ctx, target);
            quote!(delete $(&target_t))
        }
        ExprKind::ApplyType { object, params } => {
            let object_t = expr_tokens(ctx, object);
            if params.is_empty() {
                object_t
            } else {
                let types: Vec<Tokens> = params
                    .iter()
                    .map(|param| {
                        if matches!(param.kind, ExprKind::Lit(Lit::Null)) {
                            quote!(*)
                        } else {
                            expr_tokens(ctx, param)
                        }
                    })
                    .collect();
                let mut joined = Tokens::new();
                for (index, ty) in types.into_iter().enumerate() {
                    if index > 0 {
                        joined.append(static_literal(", "));
                    }
                    joined.append(ty);
                }
                quote!($(&object_t).<$(&joined)>)
            }
        }
        ExprKind::Descendants { object, name } => {
            let object_t = base_tokens(ctx, object);
            let name_t = expr_tokens(ctx, name);
            quote!($(&object_t)..$(&name_t))
        }
        ExprKind::Next {
            value,
            index,
            obj,
            local_reg,
        } => {
            if let Some(local) = local_reg {
                expr_tokens(ctx, local)
            } else {
                let callee: Tokens =
                    quote!($(static_literal(if *value { "§§nextvalue" } else { "§§nextname" })));
                let index_t = expr_tokens(ctx, index);
                let obj_t = expr_tokens(ctx, obj);
                CallItem::tokens(&callee, &[index_t, obj_t])
            }
        }
        ExprKind::HasNext { obj, index } => {
            let callee: Tokens = quote!($(static_literal("§§hasnext")));
            let obj_t = obj
                .as_ref()
                .map_or_else(|| quote!(null), |o| try_expr_tokens(ctx, o));
            let index_t = index
                .as_ref()
                .map_or_else(|| quote!(null), |i| try_expr_tokens(ctx, i));
            CallItem::tokens(&callee, &[obj_t, index_t])
        }
        ExprKind::CheckFilter { object } => {
            let callee: Tokens = quote!($(static_literal("§§checkfilter")));
            let object_t = expr_tokens(ctx, object);
            CallItem::tokens(&callee, &[object_t])
        }
        _ => Tokens::new(),
    };
    out.append(result);
}
