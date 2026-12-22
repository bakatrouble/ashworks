// SPDX-License-Identifier: LGPL-3.0-or-later
//! Print-graph hooks and small helpers of `Graph` (split of
//! `Graph.java`): loop-boundary predicates, short-circuit
//! operand helpers, pop/stack-operation scans, and the
//! continues-command search (Rust adaptation of the aliasing
//! `getContinuesCommands` — see `count_continues_commands`).
//!
//! Java `==` identity checks on parts are `Rc::ptr_eq`;
//! `instanceof` checks are concrete downcasts; Java debug
//! prints are dropped.

use std::cell::RefCell;
use std::rc::Rc;

use super::hooks_dispatch::check_part;
use super::hooks_dispatch::get_next_parts;
use super::hooks_dispatch::has_shared_operand_stack;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph::cmd_list::cmd_take_nodes;
use crate::graph::graph::handle_loop::stmt_cond_expr;
use crate::graph::graph::print_state::{
    PrintCx, dialect_of, is_block_stmt, temp_index_of_expr, through_duplicate,
};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::contains_part;
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::StmtList;
use crate::ir::{Expr, ExprKind, ExprRef, Stmt};

fn opt_ptr_eq(a: Option<&GraphPartRef>, b: &GraphPartRef) -> bool {
    a.is_some_and(|part| Rc::ptr_eq(part, b))
}

pub fn part_is_loop_cont_bre_pre(
    _graph: &GraphContext,
    part: &GraphPartRef,
    loops: &[LoopRef],
    _throw_states: &[ThrowState],
) -> bool {
    for el in loops {
        let borrowed = el.borrow();
        if borrowed.phase == 1
            && (opt_ptr_eq(borrowed.loop_break.as_ref(), part)
                || opt_ptr_eq(borrowed.loop_continue.as_ref(), part)
                || opt_ptr_eq(borrowed.loop_pre_continue.as_ref(), part))
        {
            return true;
        }
    }
    false
}

pub fn is_loop_break_target(
    graph: &GraphContext,
    boundary: Option<&GraphPartRef>,
    part: &GraphPartRef,
) -> bool {
    let Some(code) = &graph.code else {
        return boundary.is_some_and(|b| Rc::ptr_eq(b, part));
    };
    if boundary.is_some_and(|b| Rc::ptr_eq(b, part)) {
        return true;
    }
    let mut boundary = boundary.cloned();
    while let Some(current) = boundary.clone() {
        let (start, end, next_count) = {
            let borrowed = current.borrow();
            (borrowed.start, borrowed.end, borrowed.next_parts.len())
        };
        if start != end
            || start < 0
            || start >= code.size()
            || !code.get(start).is_jump()
            || next_count != 1
        {
            break;
        }
        let next = current.borrow().next_parts[0].clone();
        if Rc::ptr_eq(&next, part) {
            return true;
        }
        boundary = Some(next);
    }
    false
}

pub fn base_can_handle_loop(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    _part: &GraphPartRef,
    _loops: &[LoopRef],
    _throw_states: &[ThrowState],
) -> bool {
    true
}

pub fn base_can_use_precontinue(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    _loop: &LoopRef,
) -> bool {
    true
}

pub fn base_can_handle_visited(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    _part: &GraphPartRef,
) -> bool {
    true
}

pub fn base_is_part_return_only(_graph: &GraphContext, _part: &GraphPartRef) -> bool {
    false
}

#[must_use]
pub fn can_be_commaised(list: &[Stmt]) -> bool {
    !list.iter().any(is_block_stmt)
}

pub fn base_get_if_expression(
    _graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<Stmt>,
) -> Option<ExprRef> {
    let ld = local_data.ir_local_data();
    stack.pop_ir(&ld, dialect_of(local_data))
}

pub fn is_terminal_exit_part(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    part: &GraphPartRef,
    throw_states: &[ThrowState],
) -> bool {
    let Some(code) = &graph.code else {
        return false;
    };
    let end = part.borrow().end;
    if end < 0 || end >= code.size() || !get_next_parts(graph, local_data, part).is_empty() {
        return false;
    }
    if !code.get(end).is_exit() {
        return false;
    }
    for ts in throw_states {
        if ts.state != 1 && contains_part(&ts.throwing_parts, part) {
            return false;
        }
    }
    true
}

pub fn get_short_circuit_left_side(
    _graph: &GraphContext,
    previous: ExprRef,
    condition: &ExprRef,
    output: &mut Vec<Stmt>,
    stack: &mut TranslateStack,
) -> ExprRef {
    let dup_index = match &condition.kind {
        ExprKind::Temp {
            index, dup: true, ..
        } => Some(*index),
        _ => None,
    };
    if let Some(index) = dup_index
        && matches!(output.last(), Some(Stmt::TempAssign { index: out_index, .. }) if *out_index == index)
    {
        output.pop();
        stack.move_push_stmts_to_stack(output);
        return through_duplicate(&previous);
    }
    // A saved value can have statements between evaluation
    // and this use; keep the read when it cannot inline.
    if temp_index_of_expr(&previous).is_some() {
        previous
    } else {
        through_duplicate(&previous)
    }
}

#[must_use]
pub fn is_short_circuit_expression(item: &Stmt) -> bool {
    !is_block_stmt(item)
}

#[must_use]
pub fn base_get_short_circuit_right_side(
    _graph: &GraphContext,
    commands: &[Stmt],
) -> Option<ExprRef> {
    let last_index = commands.len().checked_sub(1)?;
    if last_index < 1
        || !matches!(commands[0], Stmt::Pop(..))
        || !matches!(&commands[last_index], Stmt::Push { value: Some(_), .. })
        || !commands[1..last_index]
            .iter()
            .all(is_short_circuit_expression)
    {
        return None;
    }
    let Stmt::Push {
        value: Some(right_side),
        ..
    } = &commands[last_index]
    else {
        return None;
    };
    let right_side = right_side.clone();
    if last_index > 1 {
        let mut exprs: Vec<ExprRef> = commands[1..last_index].iter().map(stmt_cond_expr).collect();
        exprs.push(right_side);
        return Some(Expr::new(ExprKind::Comma(exprs)));
    }
    Some(right_side)
}

pub fn base_prepare_short_circuit_condition(
    _graph: &GraphContext,
    condition: ExprRef,
    _output: &mut Vec<Stmt>,
    _stack: &mut TranslateStack,
) -> ExprRef {
    condition
}

#[must_use]
pub fn base_has_shared_operand_stack(_graph: &GraphContext) -> bool {
    false
}

#[must_use]
pub fn create_translate_stack(graph: &GraphContext, path: Option<&str>) -> TranslateStack {
    let mut stack = TranslateStack::new(path.map(str::to_string));
    stack.preserve_stack_on_script_end = has_shared_operand_stack(graph);
    stack
}

pub fn stack_set_connected(
    graph: &GraphContext,
    stack: &mut TranslateStack,
    list: &CmdList,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    prev_size: usize,
) {
    // Rebinding the same cell while its checkout is pending:
    // restore into the cell first so the take below re-checks
    // out pending + directly pushed items in Java order.
    if stack
        .connected_origin
        .as_ref()
        .is_some_and(|origin| Rc::ptr_eq(origin, list))
    {
        stack_restore_connected(graph, stack, list);
    }
    stack.set_connected_output(prev_size, cmd_take_nodes(list), Some(local_data.clone()));
    stack.connected_origin = Some((*list).clone());
}

pub fn stack_restore_connected(_graph: &GraphContext, stack: &mut TranslateStack, list: &CmdList) {
    stack.connected_origin = None;
    if let Some(items) = stack.take_connected_output() {
        let mut borrowed = list.borrow_mut();
        let existing = borrowed.take_all();
        for item in items {
            borrowed.add(item);
        }
        for item in existing {
            borrowed.add(item);
        }
    }
}

/// Arguments for [`base_check`].
pub struct BaseCheckArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11, 'a12> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub current_ret: &'a4 StmtList,
    pub code: &'a5 Rc<dyn GraphSource>,
    pub stack: &'a6 mut TranslateStack,
    pub parent: Option<&'a7 GraphPartRef>,
    pub part: &'a8 GraphPartRef,
    pub stop_part: &'a9 [GraphPartRef],
    pub stop_part_kind: &'a10 [StopPartKind],
    pub output: &'a11 StmtList,
    pub current_loop: Option<&'a12 LoopRef>,
}

#[must_use]
pub fn base_check(
    args: BaseCheckArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> Option<Vec<Stmt>> {
    let BaseCheckArgs {
        graph: _graph,
        cx: _cx,
        current_ret: _current_ret,
        code: _code,
        stack: _stack,
        parent: _parent,
        part: _part,
        stop_part: _stop_part,
        stop_part_kind: _stop_part_kind,
        output: _output,
        current_loop: _current_loop,
    } = args;
    None
}

/// Arguments for [`base_check_part_output`].
pub struct BaseCheckPartOutputArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub current_ret: &'a4 StmtList,
    pub stack: &'a5 mut TranslateStack,
    pub parent: Option<&'a6 GraphPartRef>,
    pub part: &'a7 GraphPartRef,
    pub stop_part: &'a8 [GraphPartRef],
    pub stop_part_kind: &'a9 [StopPartKind],
    pub current_loop: Option<&'a10 LoopRef>,
    pub recursion_level: i32,
}

#[must_use]
pub fn base_check_part_output(
    args: BaseCheckPartOutputArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> bool {
    let BaseCheckPartOutputArgs {
        graph: _graph,
        cx: _cx,
        current_ret: _current_ret,
        stack: _stack,
        parent: _parent,
        part: _part,
        stop_part: _stop_part,
        stop_part_kind: _stop_part_kind,
        current_loop: _current_loop,
        recursion_level: _recursion_level,
    } = args;
    false
}

/// Arguments for [`base_check_part_with_output`].
pub struct BaseCheckPartWithOutputArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9> {
    pub graph: &'a1 GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub output: &'a4 StmtList,
    pub stack: &'a5 mut TranslateStack,
    pub local_data: &'a6 Rc<RefCell<dyn BaseLocalData>>,
    pub prev: Option<&'a7 GraphPartRef>,
    pub part: &'a8 GraphPartRef,
    pub all_parts: &'a9 [GraphPartRef],
}

#[must_use]
pub fn base_check_part_with_output(
    args: BaseCheckPartWithOutputArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> Option<GraphPartRef> {
    let BaseCheckPartWithOutputArgs {
        graph,
        cx: _cx,
        output: _output,
        stack: _stack,
        local_data,
        prev,
        part,
        all_parts: _all_parts,
    } = args;
    check_part(graph, &*local_data.borrow(), prev, part)
}
