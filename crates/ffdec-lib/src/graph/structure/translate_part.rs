// SPDX-License-Identifier: LGPL-3.0-or-later
//! Part translation of `Graph` (split of `Graph.java`):
//! `translatePartGetStack` (both forms), `translatePart`,
//! `getLastPartSourceItem`, and the `checkLoop` pair.
//!
//! Rust ownership notes (documented deviations from Java
//! aliasing): the caller's output list is taken into the
//! `TranslateStack` via `mem::take` for the duration of each
//! sub-part and restored afterwards (`take_connected_output`);
//! `local_data` is the shared `Rc<RefCell<dyn BaseLocalData>>`
//! cell also held by the stack (Java: one aliased object).
//! Java interrupt checks are not modeled in this crate.

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::graph_part::{GraphPart, GraphPartRef, contains_part};
use crate::graph::graph_part_change_exception::GraphPartChangeException;
use crate::graph::graph_source::TranslatePartArgs;
use crate::graph::ir::node::Node;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::loop_::LoopRef;
use crate::graph::print::print_state::dialect_of;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

pub fn translate_part_get_stack(
    graph: &GraphContext,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    part: &GraphPartRef,
    stack: &TranslateStack,
    static_operation: i32,
) -> Result<Option<ItemId>, GraphPartChangeException> {
    let mut stack = stack.clone();
    let mut output: Vec<ItemId> = Vec::new();
    translate_part(
        graph,
        &mut output,
        local_data,
        part,
        &mut stack,
        static_operation,
        None,
    )?;
    Ok(stack.pop())
}

pub fn translate_part_get_stack_with_output(
    graph: &GraphContext,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    part: &GraphPartRef,
    stack: &TranslateStack,
    static_operation: i32,
    output: &mut Vec<ItemId>,
) -> Result<Option<ItemId>, GraphPartChangeException> {
    let mut stack = stack.clone();
    output.clear();
    let mut part = part.clone();
    translate_part(
        graph,
        output,
        local_data,
        &part,
        &mut stack,
        static_operation,
        None,
    )?;
    loop {
        let next = {
            let borrowed = part.borrow();
            if borrowed.next_parts.len() == 1 && borrowed.next_parts[0].borrow().refs.len() == 1 {
                Some(borrowed.next_parts[0].clone())
            } else {
                None
            }
        };
        match next {
            Some(next_part) => {
                part = next_part;
                translate_part(
                    graph,
                    output,
                    local_data,
                    &part,
                    &mut stack,
                    static_operation,
                    None,
                )?;
            }
            None => break,
        }
    }
    Ok(stack.pop())
}

pub fn translate_part_get_stack_with_output_ir(
    graph: &GraphContext,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    part: &GraphPartRef,
    stack: &TranslateStack,
    static_operation: i32,
) -> Result<
    (
        Option<crate::graph::ir::ExprRef>,
        Vec<crate::graph::ir::Stmt>,
    ),
    GraphPartChangeException,
> {
    let mut cloned_stack = stack.clone();
    let mut output: Vec<ItemId> = Vec::new();
    let mut part = part.clone();
    translate_part(
        graph,
        &mut output,
        local_data,
        &part,
        &mut cloned_stack,
        static_operation,
        None,
    )?;
    loop {
        let next = {
            let borrowed = part.borrow();
            if borrowed.next_parts.len() == 1 && borrowed.next_parts[0].borrow().refs.len() == 1 {
                Some(borrowed.next_parts[0].clone())
            } else {
                None
            }
        };
        match next {
            Some(next_part) => {
                part = next_part;
                translate_part(
                    graph,
                    &mut output,
                    local_data,
                    &part,
                    &mut cloned_stack,
                    static_operation,
                    None,
                )?;
            }
            None => break,
        }
    }
    let ld = local_data.borrow().ir_local_data();
    let dialect = dialect_of(&*local_data.borrow());
    let top = cloned_stack.pop_ir(&ld.shared, &ld.state, dialect);
    let stmts = cloned_stack.convert_queue_ir(&output, &ld.shared, &ld.state, dialect);
    Ok((top, stmts))
}

pub fn translate_part(
    graph: &GraphContext,
    output: &mut Vec<ItemId>,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    part: &GraphPartRef,
    stack: &mut TranslateStack,
    static_operation: i32,
    path: Option<&str>,
) -> Result<(), GraphPartChangeException> {
    let Some(code) = &graph.code else {
        return Ok(());
    };
    let code = code.clone();
    let sub = GraphPart::sub_parts(part);
    let owned_output: Vec<Node> = std::mem::take(output)
        .into_iter()
        .map(Node::from_id)
        .collect();
    stack.set_connected_output(0, owned_output, Some(local_data.clone()));
    let mut result: Result<(), GraphPartChangeException> = Ok(());
    for p in &sub {
        let (start, end) = {
            let mut borrowed = p.borrow_mut();
            if borrowed.end == -1 {
                borrowed.end = code.size() - 1;
            }
            if borrowed.start == code.size() {
                continue;
            }
            if borrowed.end == code.size() {
                borrowed.end -= 1;
            }
            (borrowed.start, borrowed.end)
        };
        // Java passes the same list object as both the stack's
        // connected output and `output`. Rust cannot alias, so
        // the connected output stays in the stack and items the
        // source appends directly go to a scratch list merged
        // back after each sub-part (documented deviation;
        // within one instruction the two routes' items keep
        // their relative order per route).
        let mut scratch: Vec<ItemId> = Vec::new();
        if let Err(ex) = code.translate_part(TranslatePartArgs {
            output: &mut scratch,
            graph,
            part,
            local_data,
            stack,
            start,
            end,
            static_operation,
            path,
        }) {
            result = Err(ex);
            break;
        }
        if !scratch.is_empty()
            && let Some(mut connected) = stack.take_connected_output()
        {
            connected.extend(scratch.into_iter().map(Node::from_id));
            stack.set_connected_output(0, connected, Some(local_data.clone()));
        }
    }
    if let Some(connected) = stack.take_connected_output() {
        *output = connected.into_iter().map(Node::into_id).collect();
    }
    result
}

#[must_use]
pub fn get_last_part_source_item(graph: &GraphContext, part: &GraphPartRef) -> Option<SourceId> {
    let code = graph.code.as_ref()?;
    let mut part = part.clone();
    loop {
        let next = {
            let borrowed = part.borrow();
            if borrowed.next_parts.len() == 1 && borrowed.next_parts[0].borrow().refs.len() == 1 {
                Some(borrowed.next_parts[0].clone())
            } else {
                None
            }
        };
        match next {
            Some(next_part) => part = next_part,
            None => break,
        }
    }
    let mut end = part.borrow().end;
    if end >= code.size() {
        end = code.size() - 1;
    }
    Some(code.get(end))
}

pub fn base_check_loop(
    _graph: &GraphContext,
    _output: &[crate::graph::ir::Stmt],
    part: &GraphPartRef,
    stop_part: &[GraphPartRef],
    loops: &[LoopRef],
    _throw_states: &[ThrowState],
) -> Option<crate::graph::ir::Stmt> {
    if contains_part(stop_part, part) {
        return None;
    }
    for loop_ref in loops {
        let borrowed = loop_ref.borrow();
        if borrowed.phase != 1 {
            continue;
        }
        if borrowed
            .loop_continue
            .as_ref()
            .is_some_and(|p| Rc::ptr_eq(p, part))
        {
            return Some(crate::graph::ir::Stmt::Continue {
                label: None,
                loop_id: borrowed.id,
            });
        }
        if borrowed
            .loop_break
            .as_ref()
            .is_some_and(|p| Rc::ptr_eq(p, part))
        {
            return Some(crate::graph::ir::Stmt::Break {
                label: None,
                script_end_return: false,
                loop_id: borrowed.id,
            });
        }
    }
    None
}
