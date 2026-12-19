// SPDX-License-Identifier: LGPL-3.0-or-later
//! While/for and do-while-at-end transforms of
//! `handleLoop` (split of `Graph.java` handleLoop into
//! submodule parts for the layout cap; the driver stays
//! in `handle_loop.rs`; step-7 flip onto `Stmt`).

use crate::graph::graph::Graph;
use crate::graph::graph::handle_loop::{
    invert_cond, is_logical_op_expr, single_break_id, stmt_cond_expr,
};
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::loop_::LoopRef;
use crate::ir::print_arena::{sl_is_empty, sl_take_items};
use crate::ir::{Expr, ExprKind, Stmt, UnOp};

/// Exit-item predicate over IR statements (mirrors
/// `ir::resolve_pops::is_exit_stmt`).
fn is_exit_stmt(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::ScriptEnd(_) | Stmt::Return(_) | Stmt::Throw(_))
        || matches!(stmt, Stmt::Text(text, _) if text.starts_with("§§invalid("))
        || matches!(
            stmt,
            Stmt::Expr(e) if matches!(&e.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "InvalidAvm2Item")
        )
}

fn is_break_or_continue_or_exit(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Break { .. } | Stmt::Continue { .. }) || is_exit_stmt(stmt)
}

impl Graph {
    /// While/for transform of `handleLoop` (split of
    /// `Graph.java` handleLoop): branch selection reads
    /// the leading `If` by reference and moves the
    /// chosen branch out only when transforming
    /// (FLEX-257). Returns `(loop_type_found,
    /// commands_consumed)`.
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "mirrors Java handleLoop while phase, kept whole"
    )]
    pub(crate) fn handle_loop_while_transform(
        &mut self,
        commands: &mut Vec<Stmt>,
        data: &mut LoopLocalData,
        current_id: i64,
        current_loop: &LoopRef,
    ) -> (bool, bool) {
        let mut loop_type_found = false;
        let mut commands_consumed = false;
        if !commands.is_empty() && matches!(commands[0], Stmt::If { .. }) {
            // Java aliases the If item and only reads its
            // branches to choose the loop body; deep-cloning
            // it here cloned both branches plus the
            // expression just to discard most of the copy
            // (FLEX-257). Read by reference and move the
            // chosen branch out only when transforming.
            let mut inverted = false;
            let mut breakpos2 = false;
            let mut add_break_item: Option<Stmt> = None;
            let mut branch_is_true: Option<bool> = None;
            {
                let Stmt::If {
                    cond: _,
                    then_,
                    els,
                    ..
                } = &commands[0]
                else {
                    unreachable!("checked");
                };
                if single_break_id(then_) == Some(current_id) {
                    branch_is_true = Some(false);
                    inverted = true;
                } else if single_break_id(els) == Some(current_id) {
                    branch_is_true = Some(true);
                } else if commands.len() == 2
                    && matches!(commands[1], Stmt::Break { .. })
                    && els.is_empty()
                    && !then_.is_empty()
                {
                    breakpos2 = true;
                    branch_is_true = Some(false);
                }
            }
            if let Some(branch_is_true) = branch_is_true
                && let Some(index) = Self::find_loop_item_index(&data.ret)
            {
                data.ret.borrow_mut().remove_at(index);
                let expr = {
                    let Stmt::If { cond, .. } = &commands[0] else {
                        unreachable!("checked");
                    };
                    if inverted {
                        if is_logical_op_expr(cond) {
                            invert_cond(cond)
                        } else {
                            Expr::at(
                                ExprKind::Unary {
                                    op: UnOp::Not,
                                    operand: cond.clone(),
                                    ty: None,
                                },
                                cond.line,
                            )
                        }
                    } else {
                        cond.clone()
                    }
                };
                // Move the chosen branch out of the If
                // (the husk is removed with commands[0] below).
                let mut branch_commands: Vec<Stmt> = {
                    let Stmt::If { then_, els, .. } = &mut commands[0] else {
                        unreachable!("checked");
                    };
                    if breakpos2 {
                        if inverted {
                            std::mem::take(els)
                        } else {
                            std::mem::take(then_)
                        }
                    } else if branch_is_true {
                        std::mem::take(then_)
                    } else {
                        std::mem::take(els)
                    }
                };
                if breakpos2 {
                    let bi = commands[1].clone();
                    let bi_id = match &bi {
                        Stmt::Break { loop_id, .. } => *loop_id,
                        _ => unreachable!("checked"),
                    };
                    if bi_id != current_id {
                        add_break_item = Some(bi);
                    } else if !branch_commands
                        .last()
                        .is_some_and(is_break_or_continue_or_exit)
                    {
                        branch_commands.push(bi);
                    }
                }
                commands.remove(0);
                if breakpos2 {
                    commands.remove(0);
                }
                branch_commands.append(commands);
                commands.clear();
                crate::ir::process_ifs::check_continue_at_the_end(&mut branch_commands, current_id);
                let mut final_commands: Vec<Stmt> = Vec::new();
                if !sl_is_empty(&data.precontinue_commands) {
                    let continue_count =
                        Self::count_continues_commands_stmt(&branch_commands, current_id);
                    if continue_count == 0 {
                        let pre = sl_take_items(&data.precontinue_commands);
                        branch_commands.extend(pre);
                    } else if continue_count == 1
                        && branch_commands
                            .last()
                            .is_some_and(is_break_or_continue_or_exit)
                    {
                        let pre = sl_take_items(&data.precontinue_commands);
                        Self::insert_into_first_continue_list_stmt(
                            &mut branch_commands,
                            current_id,
                            pre,
                        );
                    }
                    final_commands.extend(sl_take_items(&data.precontinue_commands));
                }
                let _ = current_loop;
                let expr_line = expr.line;
                let li_stmt: Stmt = if final_commands.is_empty() {
                    Stmt::While {
                        cond: vec![expr],
                        body: branch_commands,
                        label: None,
                        line: expr_line,
                        loop_id: current_id,
                    }
                } else {
                    Stmt::For {
                        init: Vec::new(),
                        cond: expr.clone(),
                        step: final_commands.iter().map(stmt_cond_expr).collect(),
                        body: branch_commands,
                        label: None,
                        line: expr_line,
                        loop_id: current_id,
                    }
                };
                data.li = Some(li_stmt.clone());
                data.ret.borrow_mut().add_at(index, li_stmt);
                if let Some(break_item) = add_break_item {
                    data.ret.borrow_mut().add_at(index + 1, break_item);
                }
                loop_type_found = true;
                commands_consumed = true;
            }
        }

        (loop_type_found, commands_consumed)
    }

    /// Do-while-at-end transform of `handleLoop` (split
    /// as above): reads the trailing `If` by reference
    /// and moves the chosen branch out only when
    /// transforming (FLEX-257). Returns
    /// `(loop_type_found, commands_consumed)`.
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "mirrors Java handleLoop do-while phase, kept whole"
    )]
    pub(crate) fn handle_loop_dowhile_transform(
        &mut self,
        commands: &mut Vec<Stmt>,
        data: &mut LoopLocalData,
        current_id: i64,
        _current_loop: &LoopRef,
    ) -> (bool, bool) {
        let mut loop_type_found = false;
        let mut commands_consumed = false;
        if commands
            .last()
            .is_some_and(|last| matches!(last, Stmt::If { .. }))
        {
            // Read by reference and move the chosen branch
            // out only when transforming (see While above).
            let mut branch_is_true: Option<bool> = None;
            let mut inverted = false;
            {
                let Stmt::If {
                    cond: _,
                    then_,
                    els,
                    ..
                } = commands.last().expect("checked")
                else {
                    unreachable!("checked");
                };
                if single_break_id(then_) == Some(current_id) {
                    branch_is_true = Some(false);
                    inverted = true;
                } else if single_break_id(els) == Some(current_id) {
                    branch_is_true = Some(true);
                }
            }
            if let Some(branch_is_true) = branch_is_true
                && let Some(index) = Self::find_loop_item_index(&data.ret)
            {
                data.ret.borrow_mut().remove_at(index);
                let expr = {
                    let Stmt::If { cond, .. } = commands.last().expect("checked") else {
                        unreachable!("checked");
                    };
                    if inverted {
                        invert_cond(cond)
                    } else {
                        cond.clone()
                    }
                };
                let mut branch_commands: Vec<Stmt> = {
                    let Stmt::If { then_, els, .. } = commands.last_mut().expect("checked") else {
                        unreachable!("checked");
                    };
                    if branch_is_true {
                        std::mem::take(then_)
                    } else {
                        std::mem::take(els)
                    }
                };
                crate::ir::process_ifs::check_continue_at_the_end(&mut branch_commands, current_id);
                let expr_line = expr.line;
                if branch_commands.is_empty() {
                    commands.pop();
                    let mut new_commands = std::mem::take(commands);
                    new_commands.extend(branch_commands);
                    crate::ir::process_ifs::check_continue_at_the_end(
                        &mut new_commands,
                        current_id,
                    );
                    let do_while_stmt = Stmt::DoWhile {
                        body: new_commands,
                        cond: vec![expr],
                        label: None,
                        line: expr_line,
                        loop_id: current_id,
                    };
                    data.li = Some(do_while_stmt.clone());
                    data.ret.borrow_mut().add_at(index, do_while_stmt);
                    commands_consumed = true;
                } else {
                    Self::put_back_loop_item(&data.ret, index, data.loop_item.as_ref());
                }
                loop_type_found = true;
            }
        }

        (loop_type_found, commands_consumed)
    }
}
