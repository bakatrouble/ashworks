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

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_state::PrintCx;
use crate::ir::print_arena::{StmtList, sl_is_empty, sl_take_items};
use crate::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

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
/// FLEX-282 step 7 vs Java `NotItem` wrap).
pub(crate) fn invert_cond(expr: &ExprRef) -> ExprRef {
    if let ExprKind::Lit(Lit::Bool(value)) = &expr.kind {
        return Expr::at(ExprKind::Lit(Lit::Bool(!value)), expr.line);
    }
    crate::ir::query::invert(expr)
}

/// Whether the expression is a logical-op item (Java
/// `instanceof LogicalOpItem`: true/false/not/and/or).
pub(crate) fn is_logical_op_expr(expr: &ExprRef) -> bool {
    match &expr.kind {
        ExprKind::Lit(Lit::Bool(_)) => true,
        ExprKind::Unary { op, .. } => *op == crate::ir::UnOp::Not,
        ExprKind::Binary { op, .. } => {
            matches!(op, crate::ir::BinOp::And | crate::ir::BinOp::Or)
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

impl Graph {
    /// Position of the innermost universal loop statement
    /// in a return list (Java `ret.indexOf(loopItem)`
    /// adaptation).
    pub(crate) fn find_loop_item_index(ret: &StmtList) -> Option<usize> {
        ret.borrow()
            .items()
            .iter()
            .rposition(|item| matches!(item, Stmt::UniversalLoop { .. }))
    }

    /// Finalizes a universal loop statement (Java
    /// `handleLoop`).
    #[allow(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "mirrors Java handleLoop signature and phases"
    )]
    pub fn handle_loop(
        &mut self,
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

        crate::ir::process_ifs::process_ifs(&mut commands, self.do_not_process_ifs);
        crate::ir::process_switches::process_switches_with_loop(
            &mut commands,
            current_id,
            self.supports_labeled_breaks_and_continues(),
        );
        self.process_other(&mut commands, current_id);
        crate::ir::process_ifs::check_continue_at_the_end(&mut commands, current_id);

        // DoWhile based on precontinue.
        if !loop_type_found && !commands.is_empty() {
            let continue_count = Self::count_continues_commands_stmt(&commands, current_id);
            if continue_count > 0 && data.do_while_candidate {
                let mut precontinue_items = sl_take_items(&data.precontinue_commands);
                // Read the trailing If by reference and
                // move the prefix items below instead of
                // deep-cloning them (FLEX-257).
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
                    && let Some(index) = Self::find_loop_item_index(&data.ret)
                {
                    data.ret.borrow_mut().remove_at(index);
                    precontinue_items.pop();
                    let mut expr_list: Vec<ExprRef> =
                        precontinue_items.iter().map(stmt_cond_expr).collect();
                    expr_list.push(expr.clone());
                    let do_while_stmt = Stmt::DoWhile {
                        body: std::mem::take(&mut commands),
                        cond: expr_list,
                        label: None,
                        line: expr.line,
                        loop_id: current_id,
                    };
                    data.li = Some(do_while_stmt.clone());
                    data.ret.borrow_mut().add_at(index, do_while_stmt);
                    loop_type_found = true;
                    commands_consumed = true;
                }
            }
        }

        // While loop (condition at the beginning).
        if !loop_type_found {
            let (found, consumed) = Self::handle_loop_while_transform(
                &mut commands,
                &mut data,
                current_id,
                &current_loop,
            );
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
            let (found, consumed) = Self::handle_loop_dowhile_transform(
                &mut commands,
                &mut data,
                current_id,
                &current_loop,
            );
            loop_type_found = found;
            if consumed {
                commands_consumed = true;
            }
        }

        if !loop_type_found {
            crate::ir::process_ifs::check_continue_at_the_end(&mut commands, current_id);
        }
        current_loop.borrow_mut().phase = 2;

        // checkLoop replacement hook.
        let mut s_pre_loop = data
            .s_pre_loop
            .take()
            .unwrap_or_else(|| self.create_translate_stack(cx.path));
        if let Some(li) = data.li.clone() {
            // S4: the print-time `checkLoop` hook is gone
            // (identity in every implementation; enumeration
            // recognition lives in the IR final-process
            // re-check) — the loop item passes through.
            let replaced = Some(li.clone());
            let _ = &s_pre_loop;
            let li_discriminant = std::mem::discriminant(&li);
            let loop_index = Self::find_loop_item_index(&data.ret).or_else(|| {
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

        if !commands_consumed {
            Self::write_back_commands(&data.ret, commands);
        }

        // Hoist the borrow into its own statement: a Ref kept
        // alive by an `if let` scrutinee spans the whole block
        // in Rust, so the nested printGraph walk below (which
        // restores loop phases via borrow_mut, print_graph_tail)
        // would panic "already borrowed". Java reads the field
        // directly with no such restriction.
        let loop_break = current_loop.borrow().loop_break.clone();
        if let Some(loop_break) = loop_break {
            self.print_graph(
                cx,
                &mut s_pre_loop,
                data.part.clone(),
                Some(loop_break),
                Some(data.stop_part.clone()),
                Some(data.stop_part_kind.clone()),
                Some(data.ret.clone()),
                recursion_level + 1,
            );
        }
    }
}
