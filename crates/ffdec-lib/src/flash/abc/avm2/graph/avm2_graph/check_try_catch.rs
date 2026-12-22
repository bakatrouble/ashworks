// SPDX-License-Identifier: LGPL-3.0-or-later
//! `checkTry` part B split: per-exception catch
//! printing and `TryAVM2Item` assembly (Java lines
//! 1537-1755).

use crate::flash::abc::avm2::graph::avm2_graph::check_try_assembly::AssembleTryItemArgs;
use crate::graph::graph::print_graph_args::PrintGraphInnerArgs;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_extend_plain, sl_take_items};

use super::Avm2Graph;
use super::FINALLY_KIND_STACK_BASED;
use super::check_try::TryDetection;
use super::check_try_assembly::AssemblyCtx;
use crate::graph::graph::print_graph::print_graph_inner;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::scope_stack::ScopeStack;

/// Arguments for [`check_try_catch`].
pub(super) struct CheckTryCatchArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub current_ret: &'a4 StmtList,
    pub stack: &'a5 mut TranslateStack,
    pub stop_part: &'a6 [GraphPartRef],
    pub stop_part_kind: &'a7 [StopPartKind],
    pub recursion_level: i32,
    pub detection: TryDetection,
}

impl Avm2Graph {
    /// Prints catch blocks and assembles the try
    /// item (Java `checkTry` second half). Returns
    /// `true` when a try was handled (Java `true`).
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    #[must_use]
    pub(super) fn check_try_catch(
        &self,
        args: CheckTryCatchArgs<'_, '_, '_, '_, '_, '_, '_>,
    ) -> bool {
        let CheckTryCatchArgs {
            graph,
            cx,
            current_ret,
            stack,
            stop_part,
            stop_part_kind,
            recursion_level,
            detection,
        } = args;
        let TryDetection {
            mut catched_exceptions,
            catched_ids,
            finally_exception,
            finally_index,
            switched_reg,
            mut try_commands,
            mut finally_commands,
            finally_target_items,
            inlined_finally,
            finally_as_unnamed,
            default_part,
            finally_part,
            ex_after_part,
            after_part,
            catch_after_parts,
        } = detection;

        let mut catch_commands: Vec<Vec<crate::ir::Stmt>> = Vec::new();
        for ex in &catched_exceptions {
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
                cx.all_parts
                    .iter()
                    .find(|candidate| candidate.borrow().start == target_pos)
                    .cloned()
            };
            let cell2: Rc<RefCell<dyn BaseLocalData>> = {
                let borrowed = cx.local_data.borrow();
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
            if let Some(after) = &ex_after_part {
                stop_part2.push(after.clone());
                stop_part_kind2.push(StopPartKind::Other);
            }
            if let Some(part_ref) = &default_part {
                stop_part2.push(part_ref.clone());
                stop_part_kind2.push(StopPartKind::Other);
            }
            if let Some(part_ref) = &finally_part {
                stop_part2.push(part_ref.clone());
                stop_part_kind2.push(StopPartKind::Other);
            }
            for after in &catch_after_parts {
                stop_part2.push(after.clone());
                stop_part_kind2.push(StopPartKind::Other);
            }

            let mut catch_cx = PrintCx {
                has_empty_stack_pops: cx.has_empty_stack_pops,
                found_gotos: &mut *cx.found_gotos,
                part_codes: &mut *cx.part_codes,
                part_code_pos: &mut *cx.part_code_pos,
                visited: &mut *cx.visited,
                local_data: &cell2,
                all_parts: cx.all_parts,
                loops: &mut *cx.loops,
                throw_states: &mut *cx.throw_states,
                static_operation: cx.static_operation,
                path: cx.path,
            };
            let ret_cell = print_graph_inner(PrintGraphInnerArgs {
                graph,
                cx: &mut catch_cx,
                stack_in: &mut st2,
                parent_in: None,
                part_in: catch_part,
                stop_part_in: Some(stop_part2),
                stop_part_kind_in: Some(stop_part_kind2),
                ret_in: None,
                recursion_level: 0,
            });
            let mut current_catch_commands = sl_take_items(&ret_cell);

            // An unconditional exit in finally makes its
            // dispatch switch unreachable. Discard the
            // selector left by the catch before entering
            // that finally.
            let finally_kind = {
                let borrowed = cx.local_data.borrow();
                borrowed
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .and_then(|data| data.finally_kinds.get(&finally_index).copied())
            };
            let skip_selector_pop = {
                let borrowed = cx.local_data.borrow();
                borrowed
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .is_some_and(|data| data.ignored_switches.contains_key(&finally_index))
            };
            if finally_part.is_some()
                && finally_kind == Some(FINALLY_KIND_STACK_BASED)
                && !skip_selector_pop
                && !st2.is_empty()
                && st2.peek_rc().is_some_and(|peek| {
                    peek.as_any()
                        .downcast_ref::<IntegerValueAvm2Item>()
                        .is_some()
                })
            {
                st2.pop();
            }
            {
                let ld = catch_cx.ir_ld();
                let dialect = catch_cx.dialect();
                st2.finish_block_stmts(&mut current_catch_commands, true, &ld, dialect);
            }

            let mut temp_exception_pos = 0usize;
            if current_catch_commands
                .first()
                .is_some_and(|item| matches!(item, crate::ir::Stmt::With { .. }))
            {
                temp_exception_pos += 1;
            }
            while current_catch_commands.len() > temp_exception_pos
                && matches!(
                    &current_catch_commands[temp_exception_pos],
                    crate::ir::Stmt::TempAssign {
                        value: Some(value), ..
                    } if is_exception_value(value)
                )
            {
                current_catch_commands.remove(temp_exception_pos);
            }
            'loop_with: while current_catch_commands
                .first()
                .is_some_and(|item| matches!(item, crate::ir::Stmt::With { .. }))
            {
                let with_scope_reg = match &current_catch_commands[0] {
                    crate::ir::Stmt::With { target, .. } => match &target.kind {
                        crate::ir::ExprKind::Local { reg, .. } => Some(*reg),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(reg_id) = with_scope_reg {
                    // Read-only scope-stack scan: inspect the
                    // borrowed items in place instead of
                    // deep-cloning the whole scope stack per
                    // catch-with check (gdb-sampled clone storm
                    // on nested-with bodies).
                    let has_with_scope = {
                        let borrowed = cx.local_data.borrow();
                        borrowed
                            .as_any()
                            .downcast_ref::<Avm2LocalData>()
                            .is_some_and(|data| {
                                data.local_scope_stack.borrow().items().iter().any(|item| {
                                    item.as_any()
                                        .downcast_ref::<WithObjectAvm2Item>()
                                        .and_then(|with_object| {
                                            with_item(with_object.scope, |item| {
                                                item.as_any()
                                                    .downcast_ref::<SetLocalAvm2Item>()
                                                    .map(|sl| sl.reg_index)
                                            })
                                            .unwrap_or_default()
                                        })
                                        .is_some_and(|reg_index| reg_index == reg_id)
                                })
                            })
                    };
                    if has_with_scope {
                        current_catch_commands.remove(0);
                        // The set_local_pos_to_get_local_pos
                        // bookkeeping below the legacy with-item
                        // read instruction addresses the IR
                        // statement does not carry; the map is
                        // only read by the (seamed) checkSwitch
                        // optimization, so the update is skipped.
                        continue 'loop_with;
                    }
                }
                break;
            }
            if current_catch_commands.last().is_some_and(|item| {
                matches!(item, crate::ir::Stmt::AssignLocal { reg, .. } if *reg == switched_reg)
            }) {
                current_catch_commands.pop();
            }
            catch_commands.push(current_catch_commands);
        }

        for throw_state in cx.throw_states.iter_mut() {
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
            sl_extend_plain(current_ret, std::mem::take(&mut try_commands));
            return true;
        }

        if finally_as_unnamed {
            if let Some(finally_ex) = &finally_exception {
                catched_exceptions.push(finally_ex.clone());
            }
            catch_commands.push(std::mem::take(&mut finally_commands));
            finally_commands = Vec::new();
        }

        self.assemble_try_item(AssembleTryItemArgs {
            graph,
            cx,
            current_ret,
            stack,
            stop_part,
            stop_part_kind,
            recursion_level,
            ctx: AssemblyCtx {
                try_commands,
                catched_exceptions,
                catch_commands,
                finally_commands,
                finally_target_items,
                finally_exception,
                finally_index,
                inlined_finally,
                finally_as_unnamed,
                after_part,
            },
        })
    }
}

fn is_exception_value(value: &crate::ir::ExprRef) -> bool {
    match &value.kind {
        crate::ir::ExprKind::Coerce { value: inner, .. } => is_exception_value(inner),
        crate::ir::ExprKind::Exception { .. } => true,
        _ => false,
    }
}
