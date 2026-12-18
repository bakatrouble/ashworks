// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token printing for call/construct/super/member families.

use genco_as3::Tokens;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;

use super::super::names::PrintCtx;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit};
use super::expr::tokens_inner;
use super::{args_tokens, base_tokens, try_tokens, wrap_if};

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "call-family token printer kept whole"
)]
pub(super) fn call_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            let is_new_fn = matches!(callee.kind, ExprKind::FunctionRef { .. });
            let c = if shape::precedence(callee) > Prec::Primary || is_new_fn {
                wrap_if(tokens_inner(ctx, callee), true)
            } else {
                tokens_inner(ctx, callee)
            };
            let mut t = Tokens::new();
            t.append(c);
            t.append("(");
            t.append(args_tokens(ctx, args));
            t.append(")");
            t
        }
        ExprKind::CallMethod {
            receiver,
            method,
            args,
        } => {
            let mut t = Tokens::new();
            t.append(base_tokens(ctx, receiver));
            t.append(".");
            let method: &str = method;
            t.append(method);
            t.append("(");
            t.append(args_tokens(ctx, args));
            t.append(")");
            t
        }
        ExprKind::New { callee, args } => {
            let mut t = Tokens::new();
            t.append("new ");
            if matches!(callee.kind, ExprKind::FunctionRef { .. }) {
                t.append(tokens_inner(ctx, callee));
                return t;
            }
            let callee_is_call = matches!(
                callee.kind,
                ExprKind::Call { .. } | ExprKind::CallMethod { .. } | ExprKind::SuperCall { .. }
            );
            let c = if shape::precedence(callee) > Prec::Primary || callee_is_call {
                if matches!(callee.kind, ExprKind::GetDefByName { .. }) {
                    tokens_inner(ctx, callee)
                } else {
                    wrap_if(tokens_inner(ctx, callee), true)
                }
            } else {
                tokens_inner(ctx, callee)
            };
            t.append(c);
            t.append("(");
            t.append(args_tokens(ctx, args));
            t.append(")");
            t
        }
        ExprKind::GetDefByName {
            qualified,
            ns_prefix,
            name,
        } => get_def_tokens(ctx, *qualified, ns_prefix.as_deref(), name),
        ExprKind::SuperMember { prefix, name } => {
            let mut t = super_prefix_tokens(ctx, prefix.as_ref());
            t.append("super.");
            t.append(tokens_inner(ctx, name));
            t
        }
        ExprKind::SuperCall { prefix, name, args } => {
            let mut t = super_prefix_tokens(ctx, prefix.as_ref());
            t.append("super.");
            t.append(tokens_inner(ctx, name));
            t.append("(");
            t.append(args_tokens(ctx, args));
            t.append(")");
            t
        }
        ExprKind::SuperConstruct { prefix, args } => {
            let mut t = super_prefix_tokens(ctx, prefix.as_ref());
            t.append("super(");
            t.append(args_tokens(ctx, args));
            t.append(")");
            t
        }
        ExprKind::FindProperty { name } => {
            let mut t = Tokens::new();
            t.append("\u{00a7}\u{00a7}findproperty(");
            t.append(tokens_inner(ctx, name));
            t.append(")");
            t
        }
        ExprKind::Delete { target } => {
            let mut t = Tokens::new();
            t.append("delete ");
            t.append(tokens_inner(ctx, target));
            t
        }
        ExprKind::ApplyType { object, params } => {
            let mut t = Tokens::new();
            t.append(tokens_inner(ctx, object));
            if !params.is_empty() {
                t.append(".<");
                for (i, param) in params.iter().enumerate() {
                    if i > 0 {
                        t.append(",");
                    }
                    if matches!(param.kind, ExprKind::Lit(Lit::Null)) {
                        t.append("*");
                    } else {
                        t.append(tokens_inner(ctx, param));
                    }
                }
                t.append(">");
            }
            t
        }
        ExprKind::Descendants { object, name } => {
            let mut t = Tokens::new();
            t.append(wrap_if(
                tokens_inner(ctx, object),
                shape::wraps(object, Prec::Primary, WrapSide::Operand),
            ));
            t.append("..");
            t.append(tokens_inner(ctx, name));
            t
        }
        ExprKind::Next {
            value,
            index,
            obj,
            local_reg,
        } => {
            if let Some(local) = local_reg {
                return tokens_inner(ctx, local);
            }
            let mut t = Tokens::new();
            t.append(if *value {
                "\u{00a7}\u{00a7}nextvalue("
            } else {
                "\u{00a7}\u{00a7}nextname("
            });
            t.append(tokens_inner(ctx, index));
            t.append(",");
            t.append(tokens_inner(ctx, obj));
            t.append(")");
            t
        }
        ExprKind::HasNext { obj, index } => {
            let mut t = Tokens::new();
            t.append("\u{00a7}\u{00a7}hasnext(");
            match obj {
                Some(o) => t.append(try_tokens(ctx, o, "", false)),
                None => t.append("null"),
            }
            t.append(",");
            match index {
                Some(i) => t.append(try_tokens(ctx, i, "", false)),
                None => t.append("null"),
            }
            t.append(")");
            t
        }
        ExprKind::CheckFilter { object } => {
            let mut t = Tokens::new();
            t.append("\u{00a7}\u{00a7}checkfilter(");
            t.append(tokens_inner(ctx, object));
            t.append(")");
            t
        }
        _ => Tokens::new(),
    }
}

fn get_def_tokens(
    ctx: &PrintCtx,
    qualified: bool,
    ns_prefix: Option<&str>,
    name: &ExprRef,
) -> Tokens {
    let mut t = Tokens::new();
    t.append("(");
    t.append(if qualified {
        "flash.utils.getDefinitionByName"
    } else {
        "getDefinitionByName"
    });
    t.append("(");
    if let Some(prefix) = ns_prefix
        && !prefix.is_empty()
    {
        let escaped = escape_action_script_string(prefix);
        t.append("\"");
        t.append(escaped);
        t.append("\"+\".\"+");
    }
    t.append(tokens_inner(ctx, name));
    t.append("))");
    t
}

fn super_prefix_tokens(ctx: &PrintCtx, prefix: Option<&ExprRef>) -> Tokens {
    let mut t = Tokens::new();
    if let Some(p) = prefix {
        t.append(tokens_inner(ctx, p));
        t.append(".");
    }
    t
}
