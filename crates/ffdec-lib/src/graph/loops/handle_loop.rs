// SPDX-License-Identifier: LGPL-3.0-or-later
//! `handleLoop` of `Graph` (split of `Graph.java`): recognizes
//! while/for/do-while shapes from a universal loop's commands
//! and replaces the loop item in the return list.
//!
//! Step-7 flip: commands are `Vec<Stmt>` throughout; the
//! loop item is located by variant (Java `ret.indexOf(
//! loopItem)` identity becomes the last `UniversalLoop`
//! statement, LIFO handle order making it the innermost
//! pending loop, as in the legacy port).

use crate::graph::print::print_stack_ref::PrintGraphInputs;
use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::hooks::graph_hooks_base::create_translate_stack;
use crate::graph::hooks::hooks_dispatch::supports_labeled_breaks_and_continues;
use crate::graph::hooks::loop_hooks::process_other;
use crate::graph::ir::print_arena::{StmtList, sl_is_empty, sl_take_items};
use crate::graph::ir::process_ifs::check_continue_at_the_end;
use crate::graph::ir::process_ifs::process_ifs;
use crate::graph::ir::process_switches::process_switches_with_loop;
use crate::graph::ir::query::invert;
use crate::graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};
use crate::graph::loop_::LoopRef;
use crate::graph::loops::handle_loop_transform::handle_loop_dowhile_transform;
use crate::graph::loops::handle_loop_transform::handle_loop_while_transform;
use crate::graph::loops::loop_local_data::LoopLocalData;
use crate::graph::loops::loop_writeback::write_back_commands;
use crate::graph::print::print_stack_ref::print_graph;
use crate::graph::print::print_state::PrintCx;
use crate::graph::structure::continue_search::count_continues_commands_stmt;
use crate::graph::translate_stack::TranslateStack;

pub(crate) fn single_break_id(items: &[Stmt]) -> Option<i64> {
    if items.len() == 1 {
        match &items[0] {
            Stmt::Break { loop_id, .. } => Some(*loop_id),
            _ => None,
        }
    } else {
        None
    }
}

pub(crate) fn single_continue_id(items: &[Stmt]) -> Option<i64> {
    if items.len() == 1 {
        match &items[0] {
            Stmt::Continue { loop_id, .. } => Some(*loop_id),
            _ => None,
        }
    } else {
        None
    }
}

/// Legacy `expr.invert(None)` on the IR (generic
/// invert; boolean literals flip, mirroring
/// `TrueItem`/`FalseItem` invert). The IR passes
/// downstream (`process_ifs` etc.) key on this
/// operator-flipping form, so print-phase formation
/// keeps it: `!(a == b)` renders as `a != b`
/// (semantically exact; dual-run classification
///  step 7 vs Java `NotItem` wrap).
pub(crate) fn invert_cond(expr: &ExprRef) -> ExprRef {
    if let ExprKind::Lit(Lit::Bool(value)) = &expr.kind {
        return Expr::at(ExprKind::Lit(Lit::Bool(!value)), expr.line);
    }
    invert(expr)
}

/// Whether the expression is a logical-op item (Java
/// `instanceof LogicalOpItem`: true/false/not/and/or).
pub(crate) fn is_logical_op_expr(expr: &ExprRef) -> bool {
    match &expr.kind {
        ExprKind::Lit(Lit::Bool(_)) => true,
        ExprKind::Unary { op, .. } => *op == crate::graph::ir::UnOp::Not,
        ExprKind::Binary { op, .. } => {
            matches!(
                op,
                crate::graph::ir::BinOp::And | crate::graph::ir::BinOp::Or
            )
        }
        _ => false,
    }
}

/// Statement in condition/step position as an
/// expression (mirrors the boundary converter's
/// `convert_expr` over the legacy items).
pub(crate) fn stmt_cond_expr(stmt: &Stmt) -> ExprRef {
    match stmt {
        Stmt::Expr(expr) => expr.clone(),
        Stmt::Push { value, .. } => value.clone().unwrap_or_else(|| {
            Expr::new(ExprKind::Opaque {
                name: Rc::from("PushItem"),
                rendered: Rc::from(""),
                prec: 0,
            })
        }),
        Stmt::Pop(value, order) => Expr::new(ExprKind::Pop(value.clone(), *order)),
        Stmt::TempAssign { index, value } => Expr::at(
            ExprKind::Temp {
                index: *index,
                value: value.clone(),
                dup_src: false,
                dup: false,
                set: true,
                declaration: false,
            },
            value.as_ref().map_or(0, |expr| expr.line),
        ),
        Stmt::TempDecl { index, value, .. } => Expr::at(
            ExprKind::Temp {
                index: *index,
                value: Some(value.clone()),
                dup_src: false,
                dup: false,
                set: true,
                declaration: true,
            },
            value.line,
        ),
        Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
            ..
        } => Expr::at(
            ExprKind::AssignLocal {
                reg: *reg,
                value: value.clone(),
                compound_op: compound_op.clone(),
                compound_value: compound_value.clone(),
                ty: ty.clone(),
                hide_value: *hide_value,
                declared_ty: None,
            },
            value.as_ref().map_or(0, |expr| expr.line),
        ),
        Stmt::Assign {
            target,
            value,
            compound,
            ty,
            ..
        } => Expr::at(
            ExprKind::Assign {
                target: target.clone(),
                value: value.clone(),
                compound: compound.clone(),
                ty: ty.clone(),
                declared_ty: None,
                init_property: false,
            },
            target.line,
        ),
        _ => Expr::new(ExprKind::Opaque {
            name: Rc::from("Stmt"),
            rendered: Rc::from(""),
            prec: 0,
        }),
    }
}

pub(crate) fn find_loop_item_index(ret: &StmtList) -> Option<usize> {
    ret.borrow()
        .items()
        .iter()
        .rposition(|item| matches!(item, Stmt::UniversalLoop { .. }))
}

pub fn handle_loop(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    mut data: LoopLocalData,
    recursion_level: i32,
) {
    let Some(current_loop) = data.current_loop.clone() else {
        return;
    };
    let current_id = current_loop.borrow().id;
    let mut commands = sl_take_items(&data.commands);
    let mut loop_type_found = data.loop_type_found;
    let mut commands_consumed = false;

    process_ifs(&mut commands, graph.do_not_process_ifs);
    process_switches_with_loop(
        &mut commands,
        current_id,
        supports_labeled_breaks_and_continues(graph),
    );
    process_other(graph, &mut commands, current_id);
    check_continue_at_the_end(&mut commands, current_id);

    // DoWhile based on precontinue.
    if try_precontinue_dowhile(&mut data, &mut commands, current_id, loop_type_found) {
        loop_type_found = true;
        commands_consumed = true;
    }

    // While loop (condition at the beginning).
    if !loop_type_found {
        let (found, consumed) =
            handle_loop_while_transform(&mut commands, &mut data, current_id, &current_loop);
        loop_type_found = found;
        if consumed {
            commands_consumed = true;
        }
    }

    if !loop_type_found && !sl_is_empty(&data.precontinue_commands) {
        commands.extend(sl_take_items(&data.precontinue_commands));
    }

    // DoWhile (condition at the end).
    if !loop_type_found {
        let (found, consumed) =
            handle_loop_dowhile_transform(&mut commands, &mut data, current_id, &current_loop);
        loop_type_found = found;
        if consumed {
            commands_consumed = true;
        }
    }

    if !loop_type_found {
        check_continue_at_the_end(&mut commands, current_id);
    }
    current_loop.borrow_mut().phase = 2;

    let mut s_pre_loop = data
        .s_pre_loop
        .take()
        .unwrap_or_else(|| create_translate_stack(graph, cx.inputs.path));
    apply_loop_replacement(&data);

    if !commands_consumed {
        write_back_commands(&data.ret, commands);
    }

    print_loop_break(
        graph,
        cx,
        &data,
        &current_loop,
        &mut s_pre_loop,
        recursion_level,
    );
}

/// Precontinue-based DoWhile recognition; `true` when
/// the loop type was found (commands consumed).
fn try_precontinue_dowhile(
    data: &mut LoopLocalData,
    commands: &mut Vec<Stmt>,
    current_id: i64,
    loop_type_found: bool,
) -> bool {
    if loop_type_found || commands.is_empty() {
        return false;
    }
    let continue_count = count_continues_commands_stmt(commands, current_id);
    if continue_count > 0 && data.do_while_candidate {
        let mut precontinue_items = sl_take_items(&data.precontinue_commands);
        // Read the trailing If by reference and
        // move the prefix items below instead of
        // deep-cloning them.
        let trailing = precontinue_items.last().and_then(|item| {
            if let Stmt::If {
                cond, then_, els, ..
            } = item
            {
                let invert = single_break_id(then_) == Some(current_id)
                    && single_continue_id(els) == Some(current_id);
                let expr = if invert {
                    invert_cond(cond)
                } else {
                    cond.clone()
                };
                Some(expr)
            } else {
                None
            }
        });
        if let Some(expr) = trailing
            && let Some(index) = find_loop_item_index(&data.ret)
        {
            data.ret.borrow_mut().remove_at(index);
            precontinue_items.pop();
            let mut expr_list: Vec<ExprRef> =
                precontinue_items.iter().map(stmt_cond_expr).collect();
            expr_list.push(expr.clone());
            let do_while_stmt = Stmt::DoWhile {
                body: std::mem::take(commands),
                cond: expr_list,
                label: None,
                line: expr.line,
                loop_id: current_id,
            };
            data.li = Some(do_while_stmt.clone());
            data.ret.borrow_mut().add_at(index, do_while_stmt);
            return true;
        }
    }
    false
}

/// checkLoop replacement hook application.
fn apply_loop_replacement(data: &LoopLocalData) {
    // checkLoop replacement hook.
    if let Some(li) = data.li.clone() {
        // S4: the print-time `checkLoop` hook is gone
        // (identity in every implementation; enumeration
        // recognition lives in the IR final-process
        // re-check) — the loop item passes through.
        let replaced = Some(li.clone());
        let li_discriminant = std::mem::discriminant(&li);
        let loop_index = find_loop_item_index(&data.ret).or_else(|| {
            data.ret
                .borrow()
                .items()
                .iter()
                .position(|item| std::mem::discriminant(item) == li_discriminant)
        });
        match replaced {
            // Java null: the loop item is dropped.
            None => {
                if let Some(index) = loop_index {
                    data.ret.borrow_mut().remove_at(index);
                }
            }
            Some(replaced) if std::mem::discriminant(&replaced) != li_discriminant => {
                if let Some(index) = loop_index {
                    data.ret.borrow_mut().remove_at(index);
                    data.ret.borrow_mut().add_at(index, replaced);
                }
            }
            Some(_) => {}
        }
    }
}

/// Prints the loop-break part after handling.
fn print_loop_break(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    data: &LoopLocalData,
    current_loop: &LoopRef,
    s_pre_loop: &mut TranslateStack,
    recursion_level: i32,
) {
    let loop_break = current_loop.borrow().loop_break.clone();
    if let Some(loop_break) = loop_break {
        let _ = print_graph(
            graph,
            cx,
            s_pre_loop,
            &PrintGraphInputs {
                parent: data.part.clone(),
                part: Some(loop_break),
                stop_part: Some(data.stop_part.clone()),
                stop_part_kind: Some(data.stop_part_kind.clone()),
                ret: Some(data.ret.clone()),
                recursion_level: recursion_level + 1,
            },
        );
    }
}
