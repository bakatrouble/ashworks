// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-exception/finish helpers of `check_try_catch`
//! (split for the layout limit).

use ash_abc_core::structured::Exception;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::graph::avm2_graph::check_try_assembly::{
    AssembleTryItemInputs, assemble_try_item,
};
use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_graph::print_graph_with_cx;
use crate::graph::graph::print_inputs::PrintGraphInnerInputs;
use crate::graph::graph::print_state::{PrintCx, PrintInputs, PrintOutput};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::item_arena::alloc_current;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_extend_plain, sl_take_items};

use super::Avm2Graph;
use super::check_try_assembly::AssemblyCtx;
use super::check_try_catch::{catch_cleanup_commands, catch_discard_selector};

impl Avm2Graph {
    /// Per-exception catch printing of
    /// [`Self::check_try_catch`].
    pub(super) fn check_try_catch_one(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &CatchOneInputs<'_>,
        ex: &Exception,
    ) -> Vec<crate::ir::Stmt> {
        let stop_part = inputs.stop_part;
        let stop_part_kind = inputs.stop_part_kind;
        let ex_after_part = inputs.ex_after_part;
        let default_part = inputs.default_part;
        let finally_part = inputs.finally_part;
        let catch_after_parts = inputs.catch_after_parts;
        let finally_index = inputs.finally_index;
        let switched_reg = inputs.switched_reg;

        let mut st2 = stack.clone();
        st2.clear();
        let mut ex_item = ExceptionAvm2Item::new(ex.clone());
        // a finally here is a catch of any value
        ex_item.catch_all = ex.variable_name == 0 && ex.type_name == 0;
        st2.push(alloc_current(Box::new(ex_item)));

        let catch_part = {
            let target_pos = {
                let code = self.code.borrow();
                code.adr2pos(i64::from(ex.target_offset)).unwrap_or(-1)
            };
            cx.inputs
                .all_parts
                .iter()
                .find(|candidate| candidate.borrow().start == target_pos)
                .cloned()
        };
        let cell2: Rc<RefCell<dyn BaseLocalData>> = {
            let borrowed = cx.inputs.local_data.borrow();
            let data = crate::helpers::expect_some(
                borrowed.as_any().downcast_ref::<Avm2LocalData>(),
                "avm2 local data",
            );
            let mut copy = Avm2LocalData::from_other(data);
            copy.local_scope_stack = Rc::new(RefCell::new(ScopeStack::allowing_empty()));
            Rc::new(RefCell::new(copy))
        };

        let mut stop_part2: Vec<GraphPartRef> = stop_part.to_vec();
        let mut stop_part_kind2: Vec<StopPartKind> = stop_part_kind.to_vec();
        if let Some(after) = ex_after_part {
            stop_part2.push(after.clone());
            stop_part_kind2.push(StopPartKind::Other);
        }
        if let Some(part_ref) = default_part {
            stop_part2.push(part_ref.clone());
            stop_part_kind2.push(StopPartKind::Other);
        }
        if let Some(part_ref) = finally_part {
            stop_part2.push(part_ref.clone());
            stop_part_kind2.push(StopPartKind::Other);
        }
        for after in catch_after_parts {
            stop_part2.push(after.clone());
            stop_part_kind2.push(StopPartKind::Other);
        }

        let mut catch_cx = PrintCx {
            output: PrintOutput {
                found_gotos: &mut *cx.output.found_gotos,
                part_codes: &mut *cx.output.part_codes,
                part_code_pos: &mut *cx.output.part_code_pos,
                visited: &mut *cx.output.visited,
                loops: &mut *cx.output.loops,
            },
            inputs: PrintInputs {
                has_empty_stack_pops: cx.inputs.has_empty_stack_pops,
                local_data: &cell2,
                all_parts: cx.inputs.all_parts,
                throw_states: &mut *cx.inputs.throw_states,
                static_operation: cx.inputs.static_operation,
                path: cx.inputs.path,
            },
        };
        let ret_cell = print_graph_with_cx(
            graph,
            &mut catch_cx,
            &mut st2,
            &PrintGraphInnerInputs {
                parent_in: None,
                part_in: catch_part,
                stop_part_in: Some(stop_part2),
                stop_part_kind_in: Some(stop_part_kind2),
                ret_in: None,
                recursion_level: 0,
            },
        );
        let mut current_catch_commands = sl_take_items(&ret_cell);

        catch_discard_selector(
            cx.inputs.local_data,
            &mut st2,
            finally_index,
            finally_part.is_some(),
            &catch_cx,
            &mut current_catch_commands,
        );

        catch_cleanup_commands(cx, &mut current_catch_commands, switched_reg);
        current_catch_commands
    }

    /// Assembly tail of [`Self::check_try_catch`].
    pub(super) fn check_try_catch_finish(
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &CatchFinishInputs<'_>,
        outputs: &mut CatchFinishOutputs<'_>,
    ) -> bool {
        let current_ret = inputs.current_ret;
        let stop_part = inputs.stop_part;
        let stop_part_kind = inputs.stop_part_kind;
        let recursion_level = inputs.recursion_level;
        let catched_ids = inputs.catched_ids;
        let finally_index = inputs.finally_index;
        let inlined_finally = inputs.inlined_finally;
        let finally_as_unnamed = inputs.finally_as_unnamed;
        let finally_exception = inputs.finally_exception;
        let after_part = inputs.after_part;
        let switched_reg = inputs.switched_reg;
        let catch_commands = &mut *outputs.catch_commands;
        let finally_commands = &mut *outputs.finally_commands;
        let try_commands = &mut *outputs.try_commands;
        let catched_exceptions = &mut *outputs.catched_exceptions;
        for throw_state in cx.inputs.throw_states.iter_mut() {
            if catched_ids.contains(&throw_state.exception_id) {
                throw_state.state = 2;
            }
            if throw_state.exception_id == finally_index {
                throw_state.state = 2;
            }
        }

        if !inlined_finally
            && catch_commands.is_empty()
            && finally_commands.is_empty()
            && try_commands.is_empty()
        {
            return false;
        }

        // remove default assignment to switched register
        {
            let mut borrowed = current_ret.borrow_mut();
            let should_remove = borrowed.items().last().is_some_and(|item| {
                matches!(item, crate::ir::Stmt::AssignLocal { reg, .. } if *reg == switched_reg)
            });
            if should_remove && switched_reg != -1 {
                let len = borrowed.len();
                borrowed.remove_at(len - 1);
            }
        }

        if !finally_as_unnamed
            && !inlined_finally
            && catched_exceptions.is_empty()
            && finally_commands.is_empty()
        {
            sl_extend_plain(current_ret, std::mem::take(&mut *try_commands));
            return true;
        }

        if finally_as_unnamed {
            if let Some(finally_ex) = finally_exception {
                catched_exceptions.push(finally_ex.clone());
            }
            catch_commands.push(std::mem::take(&mut *finally_commands));
            *finally_commands = Vec::new();
        }

        assemble_try_item(AssembleTryItemInputs {
            graph,
            cx,
            current_ret,
            stack,
            stop_part,
            stop_part_kind,
            recursion_level,
            ctx: AssemblyCtx {
                try_commands: std::mem::take(&mut *try_commands),
                catched_exceptions: std::mem::take(&mut *catched_exceptions),
                catch_commands: std::mem::take(&mut *catch_commands),
                finally_commands: std::mem::take(&mut *finally_commands),
                finally_target_items: std::mem::take(&mut *outputs.finally_target_items),
                finally_exception: finally_exception.cloned(),
                finally_index,
                inlined_finally,
                finally_as_unnamed,
                after_part: after_part.cloned(),
            },
        })
    }
}

/// Arguments for [`Avm2Graph::check_try_catch_one`].
/// Read-only inputs of [`check_try_catch_one`].
pub(super) struct CatchOneInputs<'a> {
    pub(super) stop_part: &'a [GraphPartRef],
    pub(super) stop_part_kind: &'a [StopPartKind],
    pub(super) ex_after_part: &'a Option<GraphPartRef>,
    pub(super) default_part: &'a Option<GraphPartRef>,
    pub(super) finally_part: &'a Option<GraphPartRef>,
    pub(super) catch_after_parts: &'a [GraphPartRef],
    pub(super) finally_index: i32,
    pub(super) switched_reg: i32,
}

/// Read-only inputs of [`Avm2Graph::check_try_catch_finish`].
pub(super) struct CatchFinishInputs<'a> {
    pub(super) current_ret: &'a StmtList,
    pub(super) stop_part: &'a [GraphPartRef],
    pub(super) stop_part_kind: &'a [StopPartKind],
    pub(super) recursion_level: i32,
    pub(super) catched_ids: &'a [i32],
    pub(super) finally_index: i32,
    pub(super) inlined_finally: bool,
    pub(super) finally_as_unnamed: bool,
    pub(super) finally_exception: Option<&'a Exception>,
    pub(super) after_part: Option<&'a GraphPartRef>,
    pub(super) switched_reg: i32,
}

/// Mutable outputs of [`Avm2Graph::check_try_catch_finish`].
pub(super) struct CatchFinishOutputs<'a> {
    pub(super) catch_commands: &'a mut Vec<Vec<crate::ir::Stmt>>,
    pub(super) finally_commands: &'a mut Vec<crate::ir::Stmt>,
    pub(super) try_commands: &'a mut Vec<crate::ir::Stmt>,
    pub(super) finally_target_items: &'a mut Vec<crate::ir::Stmt>,
    pub(super) catched_exceptions: &'a mut Vec<Exception>,
}
