// SPDX-License-Identifier: LGPL-3.0-or-later
//! Call-family printer (FLEX-275 S1 split of `print_expr`).

use crate::flash::helpers::graph_text_writer::GraphTextWriter;

use super::names::PrintCtx;
use super::print_expr::{print_args, print_base, print_expr, print_expr_try};
use super::shape::{self, Prec, WrapSide};
use super::{ExprKind, ExprRef};

/// Prints call/construct/super/member-name families.
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "call-family printer kept whole"
)]
pub fn print_call_family(ctx: &PrintCtx, writer: &mut GraphTextWriter, expr: &ExprRef) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            let is_new_fn = matches!(callee.kind, ExprKind::FunctionRef { .. });
            if shape::precedence(callee) > Prec::Primary || is_new_fn {
                writer.append("(");
                print_expr(ctx, writer, callee);
                writer.append(")");
            } else {
                print_expr(ctx, writer, callee);
            }
            writer.append("(");
            print_args(ctx, writer, args);
            writer.append(")");
        }
        ExprKind::CallMethod {
            receiver,
            method,
            args,
        } => {
            print_base(ctx, writer, receiver);
            writer.append(".");
            writer.append(method);
            writer.append("(");
            print_args(ctx, writer, args);
            writer.append(")");
        }
        ExprKind::New { callee, args } => {
            writer.append("new ");
            if matches!(callee.kind, ExprKind::FunctionRef { .. }) {
                // Java ConstructAVM2Item: new-function
                // callee returns early (args not printed).
                print_expr(ctx, writer, callee);
                return;
            }
            let callee_is_call = matches!(
                callee.kind,
                ExprKind::Call { .. } | ExprKind::CallMethod { .. } | ExprKind::SuperCall { .. }
            );
            if shape::precedence(callee) > Prec::Primary || callee_is_call {
                if matches!(callee.kind, ExprKind::GetDefByName { .. }) {
                    // getDefinitionByName form prints its
                    // own parentheses (get_definition.rs).
                    print_expr(ctx, writer, callee);
                } else {
                    writer.append("(");
                    print_expr(ctx, writer, callee);
                    writer.append(")");
                }
            } else {
                print_expr(ctx, writer, callee);
            }
            writer.append("(");
            print_args(ctx, writer, args);
            writer.append(")");
        }
        ExprKind::GetDefByName {
            qualified,
            ns_prefix,
            name,
        } => {
            writer.append("(");
            writer.append(if *qualified {
                "flash.utils.getDefinitionByName"
            } else {
                "getDefinitionByName"
            });
            writer.append("(");
            if let Some(prefix) = ns_prefix
                && !prefix.is_empty()
            {
                writer.append("\"");
                writer.append(
                    &crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string(
                        prefix,
                    ),
                );
                writer.append("\"+\".\"+");
            }
            print_expr(ctx, writer, name);
            writer.append("))");
        }
        ExprKind::SuperMember { prefix, name } => {
            print_super_prefix(ctx, writer, prefix.as_ref());
            writer.append("super.");
            print_expr(ctx, writer, name);
        }
        ExprKind::SuperCall { prefix, name, args } => {
            print_super_prefix(ctx, writer, prefix.as_ref());
            writer.append("super.");
            print_expr(ctx, writer, name);
            writer.append("(");
            print_args(ctx, writer, args);
            writer.append(")");
        }
        ExprKind::SuperConstruct { prefix, args } => {
            print_super_prefix(ctx, writer, prefix.as_ref());
            writer.append("super(");
            print_args(ctx, writer, args);
            writer.append(")");
        }
        ExprKind::NameExpr { text, .. } => {
            writer.append(text);
        }
        ExprKind::FindProperty { name } => {
            writer.append("\u{00a7}\u{00a7}findproperty(");
            print_expr(ctx, writer, name);
            writer.append(")");
        }
        ExprKind::Delete { target } => {
            writer.append("delete ");
            print_expr(ctx, writer, target);
        }
        ExprKind::ApplyType { object, params } => {
            print_expr(ctx, writer, object);
            if !params.is_empty() {
                writer.append(".<");
                for (i, param) in params.iter().enumerate() {
                    if i > 0 {
                        writer.append(",");
                    }
                    if matches!(param.kind, ExprKind::Lit(super::Lit::Null)) {
                        writer.append("*");
                    } else {
                        print_expr(ctx, writer, param);
                    }
                }
                writer.append(">");
            }
        }
        ExprKind::Descendants { object, name } => {
            if shape::wraps(object, Prec::Primary, WrapSide::Operand) {
                writer.append("(");
                print_expr(ctx, writer, object);
                writer.append(")");
            } else {
                print_expr(ctx, writer, object);
            }
            writer.append("..");
            print_expr(ctx, writer, name);
        }
        ExprKind::Next {
            value,
            index,
            obj,
            local_reg,
        } => {
            if let Some(local) = local_reg {
                print_expr(ctx, writer, local);
                return;
            }
            writer.append(if *value {
                "\u{00a7}\u{00a7}nextvalue("
            } else {
                "\u{00a7}\u{00a7}nextname("
            });
            print_expr(ctx, writer, index);
            writer.append(",");
            print_expr(ctx, writer, obj);
            writer.append(")");
        }
        ExprKind::HasNext { obj, index } => {
            writer.append("\u{00a7}\u{00a7}hasnext(");
            match obj {
                Some(o) => print_expr_try(ctx, writer, o, "", false),
                None => {
                    writer.append("null");
                }
            }
            writer.append(",");
            match index {
                Some(i) => print_expr_try(ctx, writer, i, "", false),
                None => {
                    writer.append("null");
                }
            }
            writer.append(")");
        }
        ExprKind::CheckFilter { object } => {
            writer.append("\u{00a7}\u{00a7}checkfilter(");
            print_expr(ctx, writer, object);
            writer.append(")");
        }
        _ => {}
    }
}

fn print_super_prefix(ctx: &PrintCtx, writer: &mut GraphTextWriter, prefix: Option<&ExprRef>) {
    if let Some(p) = prefix {
        print_expr(ctx, writer, p);
        writer.append(".");
    }
}
