// SPDX-License-Identifier: LGPL-3.0-or-later
//! Short-circuit condition handling for
//! `ActionGraph` (split from `hooks` for the layout
//! gate): `getShortCircuitRightSide` and
//! `prepareShortCircuitCondition` overrides.
//! Step-7 flip onto IR statements/expressions.

use ffdec_graph::GraphContext;
use ffdec_graph::ir::query::has_side_effect;
use ffdec_graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt, UnOp};
use ffdec_graph::loops::handle_loop::invert_cond;
use ffdec_graph::loops::handle_loop::stmt_cond_expr;
use ffdec_graph::print::print_state::{is_block_stmt, is_exit_stmt, temp_index_of_expr};
use ffdec_graph::translate_stack::TranslateStack;

use super::super::model::action_item::is_valid_name;
use super::ActionGraph;
use ffdec_graph::hooks::graph_hooks_base::base_get_short_circuit_right_side;
use ffdec_graph::ir::query::children;

/// Whether an expression is an `§§enumerate`/
/// `§§enumeration` call shape (legacy
/// `EnumerateActionItem`/`EnumeratedValueActionItem`
/// conversions).
fn is_enumerate_call(expr: &ExprRef) -> bool {
    fn callee_name(expr: &ExprRef) -> Option<String> {
        match &expr.kind {
            ExprKind::GetVariable { name, .. } => match &name.kind {
                ExprKind::Lit(Lit::Str(text)) => Some(text.to_string()),
                _ => None,
            },
            ExprKind::Member { display, .. } => Some(display.to_string()),
            _ => None,
        }
    }
    matches!(&expr.kind, ExprKind::Call { callee, .. } if callee_name(callee).is_some_and(|n| n == "§§enumerate" || n == "§§enumeration"))
}

pub(super) fn get_short_circuit_right_side_avm2(
    state: &ActionGraph,
    graph: &GraphContext,
    commands: &[Stmt],
) -> Option<ExprRef> {
    let _ = state;
    if commands.len() == 3
        && matches!(commands[0], Stmt::Pop(..))
        && let Stmt::Push {
            value: Some(result),
            ..
        } = &commands[2]
        && let Stmt::Assign {
            target,
            value: Some(assign_value),
            compound: None,
            ..
        } = &commands[1]
    {
        // Assignment value must be a non-define,
        // compound-free store-register of the same
        // register the result reads (legacy
        // StoreRegisterActionItem checks; the
        // read-once usage refinement cannot be
        // mirrored on IR expressions and falls
        // through to the plain assignment result).
        let store_name = match &assign_value.kind {
            ExprKind::As2Store {
                name,
                define: false,
                temporary: false,
                compound: None,
                compound_value: None,
                ..
            } => Some(name.clone()),
            _ => None,
        };
        let reg_matches = match &result.kind {
            ExprKind::GetVariable { name, .. } => match &name.kind {
                ExprKind::Lit(Lit::Str(text)) => store_name
                    .as_ref()
                    .is_some_and(|store| store.as_ref() == text.as_ref()),
                _ => false,
            },
            _ => false,
        };
        if store_name.is_some() && reg_matches {
            // SetVariable with an invalid name keeps
            // the comma form (legacy name check).
            if let ExprKind::GetVariable { name, .. } = &target.kind
                && let ExprKind::Lit(Lit::Str(text)) = &name.kind
                && !is_valid_name(text.as_ref(), &["this", "super"])
            {
                return Some(Expr::at(
                    ExprKind::Comma(vec![stmt_cond_expr(&commands[1]), result.clone()]),
                    result.line,
                ));
            }
            return Some(stmt_cond_expr(&commands[1]));
        }
    }
    base_get_short_circuit_right_side(graph, commands)
}

pub(super) fn prepare_short_circuit_condition(
    state: &ActionGraph,
    _graph: &GraphContext,
    condition: ExprRef,
    output: &mut Vec<Stmt>,
    stack: &mut TranslateStack,
) -> ExprRef {
    let size = output.len();
    if state.source.version > 4 || !stack.is_empty() || size < 3 {
        return condition;
    }
    let mut push_index = size - 1;
    while push_index > 0 && is_legacy_comma_command(&output[push_index]) {
        push_index -= 1;
    }
    if push_index == 0 && is_legacy_comma_command(&output[0]) {
        return condition;
    }
    let command_count = size - push_index - 1;
    if command_count == 0 {
        return condition;
    }
    let Some(first_start) = push_index.checked_sub(command_count) else {
        return condition;
    };
    let Stmt::Push {
        value: Some(saved), ..
    } = &output[push_index]
    else {
        return condition;
    };
    let saved = saved.clone();
    if has_side_effect(&saved)
        || has_side_effect(&condition)
        || temp_index_of_expr(&saved).is_some()
        || temp_index_of_expr(&condition).is_some()
    {
        return condition;
    }
    for i in 0..command_count {
        if !is_legacy_comma_command(&output[first_start + i])
            || stmt_cond_expr(&output[first_start + i])
                != stmt_cond_expr(&output[push_index + 1 + i])
        {
            return condition;
        }
    }
    let inverted = invert_cond(&condition) == saved;
    if !inverted && condition != saved {
        return condition;
    }
    let mut commands: Vec<ExprRef> = Vec::new();
    for i in first_start..push_index {
        let item = &output[i];
        // Constant direct values carry no command.
        if let Stmt::Expr(expr) = item
            && matches!(expr.kind, ExprKind::Lit(_))
        {
            continue;
        }
        if i > first_start
            && let Stmt::Expr(gv) = item
            && let ExprKind::GetVariable { name: gv_name, .. } = &gv.kind
            && let Stmt::Assign { target, .. } = &output[i - 1]
            && matches!(&target.kind, ExprKind::GetVariable { name: sv_name, .. } if sv_name == gv_name)
        {
            continue;
        }
        commands.push(stmt_cond_expr(item));
    }
    commands.push(saved.clone());
    let left = Expr::new(ExprKind::Comma(commands));
    output.truncate(first_start);
    stack.push_ir_only(left.clone());
    if inverted {
        Expr::at(
            ExprKind::Unary {
                op: UnOp::Not,
                operand: left,
                ty: None,
            },
            condition.line,
        )
    } else {
        left
    }
}

/// Legacy comma-command validity (Java
/// `isLegacyCommaCommand` visitor) over IR statements.
fn is_legacy_comma_command(stmt: &Stmt) -> bool {
    fn expr_excluded(expr: &ExprRef, seen: &mut Vec<usize>) -> bool {
        let addr = std::rc::Rc::as_ptr(expr).cast::<()>() as usize;
        if seen.contains(&addr) {
            return false;
        }
        seen.push(addr);
        if matches!(expr.kind, ExprKind::Temp { .. } | ExprKind::Pop(..)) || is_enumerate_call(expr)
        {
            return true;
        }
        children(expr)
            .iter()
            .any(|child| expr_excluded(child, seen))
    }
    fn stmt_excluded(stmt: &Stmt, seen: &mut Vec<usize>) -> bool {
        if is_block_stmt(stmt)
            || is_exit_stmt(stmt)
            || matches!(
                stmt,
                Stmt::Break { .. }
                    | Stmt::Continue { .. }
                    | Stmt::Label(_)
                    | Stmt::Goto { .. }
                    | Stmt::Push { .. }
                    | Stmt::Pop(..)
                    | Stmt::TempAssign { .. }
                    | Stmt::TempDecl { .. }
                    | Stmt::As2TellTarget { .. }
            )
        {
            return true;
        }
        stmt.direct_exprs()
            .iter()
            .any(|expr| expr_excluded(expr, seen))
            || stmt
                .subs()
                .iter()
                .any(|sub| sub.iter().any(|s| stmt_excluded(s, seen)))
    }
    !stmt_excluded(stmt, &mut Vec::new())
}
