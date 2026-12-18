// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token emission for call/construct/super/member families.

use genco_as3::Tokens;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;

use super::super::names::PrintCtx;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit};
use super::expr::{emit_expr, emit_try};
use super::{emit_args, emit_base, sl};

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "call-family token emitter kept whole"
)]
pub(super) fn emit_call(ctx: &PrintCtx, expr: &ExprRef, out: &mut Tokens) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            let is_new_fn = matches!(callee.kind, ExprKind::FunctionRef { .. });
            let wrap = shape::precedence(callee) > Prec::Primary || is_new_fn;
            if wrap {
                sl(out, "(");
            }
            emit_expr(ctx, callee, out);
            if wrap {
                sl(out, ")");
            }
            sl(out, "(");
            emit_args(ctx, args, out);
            sl(out, ")");
        }
        ExprKind::CallMethod {
            receiver,
            method,
            args,
        } => {
            emit_base(ctx, receiver, out);
            sl(out, ".");
            out.append(method.to_string());
            sl(out, "(");
            emit_args(ctx, args, out);
            sl(out, ")");
        }
        ExprKind::New { callee, args } => {
            sl(out, "new ");
            if matches!(callee.kind, ExprKind::FunctionRef { .. }) {
                emit_expr(ctx, callee, out);
                return;
            }
            let callee_is_call = matches!(
                callee.kind,
                ExprKind::Call { .. } | ExprKind::CallMethod { .. } | ExprKind::SuperCall { .. }
            );
            let wrap = if matches!(callee.kind, ExprKind::GetDefByName { .. }) {
                false
            } else {
                shape::precedence(callee) > Prec::Primary || callee_is_call
            };
            if wrap {
                sl(out, "(");
            }
            emit_expr(ctx, callee, out);
            if wrap {
                sl(out, ")");
            }
            sl(out, "(");
            emit_args(ctx, args, out);
            sl(out, ")");
        }
        ExprKind::GetDefByName {
            qualified,
            ns_prefix,
            name,
        } => emit_get_def(ctx, *qualified, ns_prefix.as_deref(), name, out),
        ExprKind::SuperMember { prefix, name } => {
            emit_super_prefix(ctx, prefix.as_ref(), out);
            sl(out, "super.");
            emit_expr(ctx, name, out);
        }
        ExprKind::SuperCall { prefix, name, args } => {
            emit_super_prefix(ctx, prefix.as_ref(), out);
            sl(out, "super.");
            emit_expr(ctx, name, out);
            sl(out, "(");
            emit_args(ctx, args, out);
            sl(out, ")");
        }
        ExprKind::SuperConstruct { prefix, args } => {
            emit_super_prefix(ctx, prefix.as_ref(), out);
            sl(out, "super(");
            emit_args(ctx, args, out);
            sl(out, ")");
        }
        ExprKind::FindProperty { name } => {
            sl(out, "\u{00a7}\u{00a7}findproperty(");
            emit_expr(ctx, name, out);
            sl(out, ")");
        }
        ExprKind::Delete { target } => {
            sl(out, "delete ");
            emit_expr(ctx, target, out);
        }
        ExprKind::ApplyType { object, params } => {
            emit_expr(ctx, object, out);
            if !params.is_empty() {
                sl(out, ".<");
                for (i, param) in params.iter().enumerate() {
                    if i > 0 {
                        sl(out, ",");
                    }
                    if matches!(param.kind, ExprKind::Lit(Lit::Null)) {
                        sl(out, "*");
                    } else {
                        emit_expr(ctx, param, out);
                    }
                }
                sl(out, ">");
            }
        }
        ExprKind::Descendants { object, name } => {
            let wrap = shape::wraps(object, Prec::Primary, WrapSide::Operand);
            if wrap {
                sl(out, "(");
            }
            emit_expr(ctx, object, out);
            if wrap {
                sl(out, ")");
            }
            sl(out, "..");
            emit_expr(ctx, name, out);
        }
        ExprKind::Next {
            value,
            index,
            obj,
            local_reg,
        } => {
            if let Some(local) = local_reg {
                emit_expr(ctx, local, out);
                return;
            }
            sl(
                out,
                if *value {
                    "\u{00a7}\u{00a7}nextvalue("
                } else {
                    "\u{00a7}\u{00a7}nextname("
                },
            );
            emit_expr(ctx, index, out);
            sl(out, ",");
            emit_expr(ctx, obj, out);
            sl(out, ")");
        }
        ExprKind::HasNext { obj, index } => {
            sl(out, "\u{00a7}\u{00a7}hasnext(");
            match obj {
                Some(o) => emit_try(ctx, o, "", false, out),
                None => sl(out, "null"),
            }
            sl(out, ",");
            match index {
                Some(i) => emit_try(ctx, i, "", false, out),
                None => sl(out, "null"),
            }
            sl(out, ")");
        }
        ExprKind::CheckFilter { object } => {
            sl(out, "\u{00a7}\u{00a7}checkfilter(");
            emit_expr(ctx, object, out);
            sl(out, ")");
        }
        _ => {}
    }
}

fn emit_get_def(
    ctx: &PrintCtx,
    qualified: bool,
    ns_prefix: Option<&str>,
    name: &ExprRef,
    out: &mut Tokens,
) {
    sl(out, "(");
    sl(
        out,
        if qualified {
            "flash.utils.getDefinitionByName"
        } else {
            "getDefinitionByName"
        },
    );
    sl(out, "(");
    if let Some(prefix) = ns_prefix
        && !prefix.is_empty()
    {
        sl(out, "\"");
        out.append(escape_action_script_string(prefix));
        sl(out, "\"+\".\"+");
    }
    emit_expr(ctx, name, out);
    sl(out, "))");
}

fn emit_super_prefix(ctx: &PrintCtx, prefix: Option<&ExprRef>, out: &mut Tokens) {
    if let Some(p) = prefix {
        emit_expr(ctx, p, out);
        sl(out, ".");
    }
}
