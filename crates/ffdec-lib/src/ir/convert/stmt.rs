// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: statement families (FLEX-275 S2).
//! If-inversion (Java `IfItem.appendTo` print-time branch
//! selection) is applied here once, so the IR printer is a
//! dumb tree walk.

use std::rc::Rc;

use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::clauses::exception_avm2_item::{
    exception_type_name, exception_var_name,
};
use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::block_item::BlockItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::comment_item::CommentItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::doc_comment_item::DocCommentItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::empty_command::EmptyCommand;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;

use super::decl_item::decl_item_tokens;
use super::{ConvertCtx, convert_expr, has_children};
use crate::ir::expr::ExprKind;
use crate::ir::{Catch, Dialect, ExprRef, Stmt, SwitchCase};

fn exprs(ctx: &mut ConvertCtx<'_>, items: &[Box<dyn GraphTargetItem>]) -> Vec<ExprRef> {
    items
        .iter()
        .map(|i| convert_expr(ctx, i.as_ref()))
        .collect()
}

fn opt_exprs(ctx: &mut ConvertCtx<'_>, items: Option<&[Box<dyn GraphTargetItem>]>) -> Vec<ExprRef> {
    items.map_or_else(Vec::new, |v| exprs(ctx, v))
}

fn list(ctx: &mut ConvertCtx<'_>, items: Option<&[Box<dyn GraphTargetItem>]>) -> Vec<Stmt> {
    items.map_or_else(Vec::new, |v| convert_list(ctx, v))
}

/// Counted captured-text statement fallback.
fn text_stmt(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem, label: &str) -> Stmt {
    let rendered = ctx.render_text(item);
    ctx.report.fallback_renders += 1;
    if has_children(item) {
        *ctx.report
            .opaque_with_children
            .entry(label.to_string())
            .or_default() += 1;
    } else {
        *ctx.report
            .opaque_childless
            .entry(label.to_string())
            .or_default() += 1;
    }
    Stmt::Text(Rc::from(rendered.as_str()), item.needs_semicolon())
}

/// Converts a command list, collecting `with` bodies from
/// the item stream (`WithAvm2Item` opens, `WithEndAvm2Item`
/// closes), and attaching trailing command comments.
pub(super) fn convert_list(
    ctx: &mut ConvertCtx<'_>,
    items: &[Box<dyn GraphTargetItem>],
) -> Vec<Stmt> {
    let mut out: Vec<Stmt> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let item = items[i].as_ref();
        if let Some(with_item) = item.as_any().downcast_ref::<WithAvm2Item>() {
            let mut body: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            let mut depth = 1usize;
            let mut j = i + 1;
            while j < items.len() {
                let next = items[j].as_ref();
                if next.as_any().downcast_ref::<WithAvm2Item>().is_some() {
                    depth += 1;
                } else if next.as_any().downcast_ref::<WithEndAvm2Item>().is_some() {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                body.push(items[j].clone_box());
                j += 1;
            }
            let mut body_stmts = convert_list(ctx, &with_item.items);
            body_stmts.extend(convert_list(ctx, &body));
            out.push(Stmt::With {
                target: convert_expr(ctx, with_item.scope.as_ref()),
                body: body_stmts,
            });
            ctx.report.converted_stmts += 1;
            push_comment(ctx, &mut out, item);
            i = if j < items.len() { j + 1 } else { j };
            continue;
        }
        if item.as_any().downcast_ref::<WithEndAvm2Item>().is_some() {
            i += 1;
            continue;
        }
        let stmts = convert_stmt(ctx, item);
        ctx.report.converted_stmts += stmts.len();
        out.extend(stmts);
        push_comment(ctx, &mut out, item);
        i += 1;
    }
    out
}

fn push_comment(ctx: &mut ConvertCtx<'_>, out: &mut Vec<Stmt>, item: &dyn GraphTargetItem) {
    let _ = ctx;
    if !item.base().comment.is_empty() {
        out.push(Stmt::Comment(Rc::from(item.base().comment.as_str())));
    }
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "statement dispatch chain"
)]
fn convert_stmt(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> Vec<Stmt> {
    if let Some(tokens) = decl_item_tokens(ctx, item) {
        return vec![Stmt::Decl(tokens)];
    }
    let any = item.as_any();
    if let Some(while_item) = any.downcast_ref::<WhileItem>() {
        return vec![Stmt::While {
            cond: opt_exprs(ctx, while_item.expression.as_deref()),
            body: list(ctx, while_item.commands.as_deref()),
            label: while_item
                .label_used()
                .then_some(while_item.loop_base().loop_id()),
        }];
    }
    if let Some(v) = any.downcast_ref::<WithAvm2Item>() {
        return vec![Stmt::With {
            target: convert_expr(ctx, v.scope.as_ref()),
            body: convert_list(ctx, &v.items),
        }];
    }
    if let Some(v) = any.downcast_ref::<UniversalLoopItem>() {
        return convert_stmt(ctx, v.while_item());
    }
    if let Some(v) = any.downcast_ref::<IfItem>() {
        return vec![super::stmt_if::convert_if(ctx, v)];
    }
    if let Some(v) = any.downcast_ref::<DoWhileItem>() {
        return vec![Stmt::DoWhile {
            body: list(ctx, v.commands.as_deref()),
            cond: opt_exprs(ctx, v.expression.as_deref()),
            label: v.label_used().then_some(v.loop_base().loop_id()),
        }];
    }
    if let Some(v) = any.downcast_ref::<ForItem>() {
        return vec![Stmt::For {
            init: opt_exprs(ctx, v.first_commands.as_deref()),
            cond: convert_expr(ctx, v.expression.as_ref()),
            step: opt_exprs(ctx, v.final_commands.as_deref()),
            body: list(ctx, v.commands.as_deref()),
            label: v.label_used().then_some(v.loop_base().loop_id()),
        }];
    }
    if let Some(v) = any.downcast_ref::<ForInAvm2Item>() {
        return vec![Stmt::ForIn {
            each: false,
            expr: convert_expr(ctx, v.expression.as_ref()),
            body: list(ctx, v.commands.as_deref()),
            label: v.label_used().then_some(v.loop_base().loop_id()),
        }];
    }
    if let Some(v) = any.downcast_ref::<ForEachInAvm2Item>() {
        return vec![Stmt::ForIn {
            each: true,
            expr: convert_expr(ctx, v.expression.as_ref()),
            body: list(ctx, v.commands.as_deref()),
            label: v.label_used().then_some(v.loop_base().loop_id()),
        }];
    }
    if let Some(v) = any.downcast_ref::<SwitchItem>() {
        let mut cases = Vec::new();
        for (index, commands) in v.case_commands.iter().enumerate() {
            let values: Vec<ExprRef> = v
                .values_mapping
                .iter()
                .enumerate()
                .filter(|(_, mapped)| **mapped == i32::try_from(index).unwrap_or(-1))
                .map(|(k, _)| convert_expr(ctx, v.case_values[k].as_ref()))
                .collect();
            cases.push(SwitchCase {
                values,
                body: convert_list(ctx, commands),
            });
        }
        return vec![Stmt::Switch {
            scrutinee: convert_expr(ctx, v.switched_object.as_ref()),
            cases,
            label: v.label_used().then_some(v.loop_base().loop_id()),
        }];
    }
    if let Some(v) = any.downcast_ref::<TryAvm2Item>() {
        let catches = v
            .catch_exceptions
            .iter()
            .enumerate()
            .map(|(index, exception)| {
                let mut var = exception_var_name(exception, ctx.ld);
                if var.is_empty() {
                    var.clone_from(&v.fin_catch_name);
                }
                Catch {
                    var,
                    ty: exception_type_name(exception, ctx.ld),
                    body: v
                        .catch_commands
                        .get(index)
                        .map_or_else(Vec::new, |c| convert_list(ctx, c)),
                }
            })
            .collect();
        return vec![Stmt::Try {
            body: list(ctx, v.try_commands.as_deref()),
            catches,
            finally: v.finally_commands.as_ref().map(|f| convert_list(ctx, f)),
        }];
    }
    if let Some(v) = any.downcast_ref::<BreakItem>() {
        let required = v.label_required();
        return vec![Stmt::Break {
            label: required.then_some(v.loop_id),
            script_end_return: required && v.is_script_end && ctx.dialect == Dialect::As2,
        }];
    }
    if let Some(v) = any.downcast_ref::<ContinueItem>() {
        return vec![Stmt::Continue {
            label: v.label_required().then_some(v.loop_id),
        }];
    }
    if let Some(v) = any.downcast_ref::<LabelItem>() {
        return vec![Stmt::Label(Rc::from(v.label_name.as_str()))];
    }
    if let Some(v) = any.downcast_ref::<GotoItem>() {
        return vec![Stmt::Goto {
            label: v.label_name.clone().map(|s| Rc::from(s.as_str())),
            body: v.target_commands.as_ref().map(|c| convert_list(ctx, c)),
        }];
    }
    if let Some(v) = any.downcast_ref::<BlockItem>() {
        return vec![Stmt::Block(convert_list(ctx, &v.commands))];
    }
    if let Some(v) = any.downcast_ref::<ReturnValueAvm2Item>() {
        let value = v.get_value().map(|x| convert_expr(ctx, x));
        return vec![Stmt::Return(value)];
    }
    if any.downcast_ref::<ReturnVoidAvm2Item>().is_some() {
        return vec![Stmt::Return(None)];
    }
    if let Some(v) = any.downcast_ref::<ThrowAvm2Item>() {
        let value = v.get_value().map_or_else(
            || crate::ir::Expr::new(ExprKind::Empty),
            |x| convert_expr(ctx, x),
        );
        return vec![Stmt::Throw(value)];
    }
    if let Some(v) = any.downcast_ref::<PushItem>() {
        let value = v.value().map(|x| convert_expr(ctx, x));
        return vec![Stmt::Push {
            value,
            as_comment: v.as_comment,
        }];
    }
    if let Some(v) = any.downcast_ref::<PopItem>() {
        let value = v
            .resolved_value
            .as_ref()
            .map(|x| convert_expr(ctx, x.as_ref()));
        return vec![Stmt::Pop(value)];
    }
    if any.downcast_ref::<EmptyCommand>().is_some() {
        return vec![Stmt::Empty];
    }
    if any.downcast_ref::<CommentItem>().is_some() {
        let rendered = ctx.render_text(item);
        return vec![Stmt::Text(Rc::from(rendered.as_str()), false)];
    }
    if any.downcast_ref::<DocCommentItem>().is_some() {
        let rendered = ctx.render_text(item);
        return vec![Stmt::Text(
            Rc::from(rendered.as_str()),
            item.needs_semicolon(),
        )];
    }
    if any.downcast_ref::<ScriptEndItem>().is_some() {
        let rendered = ctx.render_text(item);
        return vec![Stmt::Text(Rc::from(rendered.as_str()), false)];
    }
    if any.downcast_ref::<DeclarationAvm2Item>().is_some() {
        let rendered = ctx.render_text(item);
        ctx.report.name_captured += 1;
        return vec![Stmt::Text(
            Rc::from(rendered.as_str()),
            item.needs_semicolon(),
        )];
    }
    if let Some(v) = any.downcast_ref::<SetTemporaryItem>() {
        if let Some(value) = v.value() {
            if v.declaration {
                let unwrapped =
                    crate::graph::model::has_temp_index::unwrap_temp_chain(value, v.temp_index);
                let header = if ctx.dialect == Dialect::As3 {
                    format!("var _temp_{}:* = ", v.temp_index)
                } else {
                    format!("var _temp_{} = ", v.temp_index)
                };
                return vec![Stmt::TempDecl {
                    header: Rc::from(header.as_str()),
                    value: convert_expr(ctx, unwrapped),
                }];
            }
            return vec![Stmt::TempAssign {
                index: v.temp_index,
                value: Some(convert_expr(ctx, value)),
            }];
        }
        return vec![text_stmt(ctx, item, "SetTemporaryItem")];
    }
    if any.downcast_ref::<SetSlotAvm2Item>().is_some() {
        let converted = convert_expr(ctx, item);
        if let ExprKind::Assign {
            target,
            value,
            compound,
            ty,
        } = &converted.kind
        {
            return vec![Stmt::Assign {
                target: target.clone(),
                value: value.clone(),
                compound: compound.clone(),
                ty: ty.clone(),
            }];
        }
        return vec![Stmt::Expr(converted)];
    }
    // Everything else (set-local/property expr forms,
    // construct-super, inc-local, AS2 statements) rides
    // the expression converter; unmodelled statements fall
    // back to counted captured text.
    let converted = convert_expr(ctx, item);
    if matches!(converted.kind, ExprKind::Opaque { .. }) {
        // Re-render as statement text with the old
        // semicolon flag (the opaque expr already captured
        // the text; reuse it).
        if let ExprKind::Opaque { rendered, .. } = &converted.kind {
            return vec![Stmt::Text(rendered.clone(), item.needs_semicolon())];
        }
    }
    vec![Stmt::Expr(converted)]
}
