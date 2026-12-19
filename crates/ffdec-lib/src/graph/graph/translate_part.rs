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

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_part::{GraphPart, GraphPartRef, contains_part};
use crate::graph::graph_part_change_exception::GraphPartChangeException;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Translates a part and pops the stack top (Java final
    /// `translatePartGetStack`): the stack is cloned first.
    pub fn translate_part_get_stack(
        &self,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        part: &GraphPartRef,
        stack: &TranslateStack,
        static_operation: i32,
    ) -> Result<Option<Box<dyn GraphTargetItem>>, GraphPartChangeException> {
        let mut stack = stack.clone();
        let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        self.translate_part(
            &mut output,
            local_data,
            part,
            &mut stack,
            static_operation,
            None,
        )?;
        Ok(stack.pop())
    }

    /// Translates a part (following single-next/single-ref
    /// chains) and pops the stack top (Java final
    /// `translatePartGetStack` with output; output is cleared
    /// first). Returns the popped item, if any.
    pub fn translate_part_get_stack_with_output(
        &self,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        part: &GraphPartRef,
        stack: &TranslateStack,
        static_operation: i32,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
    ) -> Result<Option<Box<dyn GraphTargetItem>>, GraphPartChangeException> {
        let mut stack = stack.clone();
        output.clear();
        let mut part = part.clone();
        self.translate_part(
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
                if borrowed.next_parts.len() == 1 && borrowed.next_parts[0].borrow().refs.len() == 1
                {
                    Some(borrowed.next_parts[0].clone())
                } else {
                    None
                }
            };
            match next {
                Some(next_part) => {
                    part = next_part;
                    self.translate_part(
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

    /// IR variant of `translate_part_get_stack_with_output`
    /// (step-7 flip): returns the popped top as IR and
    /// the translated output as statements.
    pub fn translate_part_get_stack_with_output_ir(
        &self,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        part: &GraphPartRef,
        stack: &TranslateStack,
        static_operation: i32,
    ) -> Result<(Option<crate::ir::ExprRef>, Vec<crate::ir::Stmt>), GraphPartChangeException> {
        let mut cloned_stack = stack.clone();
        let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        let mut part = part.clone();
        self.translate_part(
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
                if borrowed.next_parts.len() == 1 && borrowed.next_parts[0].borrow().refs.len() == 1
                {
                    Some(borrowed.next_parts[0].clone())
                } else {
                    None
                }
            };
            match next {
                Some(next_part) => {
                    part = next_part;
                    self.translate_part(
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
        let dialect = crate::graph::graph::print_state::dialect_of(&*local_data.borrow());
        let top = cloned_stack.pop_ir(&ld, dialect);
        let stmts = cloned_stack.convert_queue_ir(&output, &ld, dialect);
        Ok((top, stmts))
    }

    /// Translates one part (Java final `translatePart`): each
    /// sub-part range is handed to `GraphSource::translate_part`.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the 7-argument Java translatePart"
    )]
    pub fn translate_part(
        &self,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        part: &GraphPartRef,
        stack: &mut TranslateStack,
        static_operation: i32,
        path: Option<&str>,
    ) -> Result<(), GraphPartChangeException> {
        let Some(code) = &self.code else {
            return Ok(());
        };
        let code = code.clone();
        let sub = GraphPart::sub_parts(part);
        let owned_output: Vec<crate::ir::node::Node> = std::mem::take(output)
            .into_iter()
            .map(crate::ir::node::Node::from_legacy)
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
            let mut scratch: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            if let Err(ex) = code.translate_part(
                &mut scratch,
                self,
                part,
                local_data,
                stack,
                start,
                end,
                static_operation,
                path,
            ) {
                result = Err(ex);
                break;
            }
            if !scratch.is_empty()
                && let Some(mut connected) = stack.take_connected_output()
            {
                connected.extend(scratch.into_iter().map(crate::ir::node::Node::from_legacy));
                stack.set_connected_output(0, connected, Some(local_data.clone()));
            }
        }
        if let Some(connected) = stack.take_connected_output() {
            *output = connected
                .into_iter()
                .map(crate::ir::node::Node::into_legacy)
                .collect();
        }
        result
    }

    /// Source item at the end of a part, following single-ref
    /// chains (Java `getLastPartSourceItem`).
    #[must_use]
    pub fn get_last_part_source_item(
        &self,
        part: &GraphPartRef,
    ) -> Option<Rc<dyn GraphSourceItem>> {
        let code = self.code.as_ref()?;
        let mut part = part.clone();
        loop {
            let next = {
                let borrowed = part.borrow();
                if borrowed.next_parts.len() == 1 && borrowed.next_parts[0].borrow().refs.len() == 1
                {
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

    /// Continue/break item for the current part, if any (Java
    /// final `checkLoop`).
    pub fn base_check_loop(
        &self,
        _output: &[crate::ir::Stmt],
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        loops: &[LoopRef],
        _throw_states: &[ThrowState],
    ) -> Option<crate::ir::Stmt> {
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
                return Some(crate::ir::Stmt::Continue {
                    label: None,
                    loop_id: borrowed.id,
                });
            }
            if borrowed
                .loop_break
                .as_ref()
                .is_some_and(|p| Rc::ptr_eq(p, part))
            {
                return Some(crate::ir::Stmt::Break {
                    label: None,
                    script_end_return: false,
                    loop_id: borrowed.id,
                });
            }
        }
        None
    }

    /// Hook: replace a loop item (Java `checkLoop(LoopItem...)`;
    /// base returns the item unchanged). Java returns null to
    /// signal the loop item is dropped from the output.
    pub fn check_loop_item(
        &self,
        output: &crate::ir::print_arena::StmtList,
        loop_item: &crate::ir::Stmt,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        stack: &mut TranslateStack,
    ) -> Option<crate::ir::Stmt> {
        match &self.hooks {
            Some(hooks) => hooks.check_loop_item(
                self,
                output,
                loop_item,
                local_data,
                loops,
                throw_states,
                stack,
            ),
            None => {
                self.base_check_loop_item(output, loop_item, local_data, loops, throw_states, stack)
            }
        }
    }

    /// Base `checkLoop(LoopItem...)` (Java base body:
    /// return the loop item unchanged).
    pub fn base_check_loop_item(
        &self,
        _output: &crate::ir::print_arena::StmtList,
        loop_item: &crate::ir::Stmt,
        _local_data: &dyn BaseLocalData,
        _loops: &[LoopRef],
        _throw_states: &[ThrowState],
        _stack: &mut TranslateStack,
    ) -> Option<crate::ir::Stmt> {
        let _ = self;
        Some(loop_item.clone())
    }
}
