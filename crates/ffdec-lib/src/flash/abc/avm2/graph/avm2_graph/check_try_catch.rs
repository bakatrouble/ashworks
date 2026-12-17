// SPDX-License-Identifier: LGPL-3.0-or-later
//! `checkTry` part B split: per-exception catch
//! printing and `TryAVM2Item` assembly (Java lines
//! 1537-1755).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_extend_plain, cmd_take_items};
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::FINALLY_KIND_STACK_BASED;
use super::check_try::TryDetection;
use super::check_try_assembly::AssemblyCtx;

impl Avm2Graph {
    /// Prints catch blocks and assembles the try
    /// item (Java `checkTry` second half). Returns
    /// `true` when a try was handled (Java `true`).
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::expect_used,
        reason = "faithful port of the Java checkTry catch/assembly half; expects guard the checked local-data downcast"
    )]
    pub(super) fn check_try_catch(
        &self,
        graph: &mut Graph,
        cx: &mut PrintCx<'_>,
        current_ret: &CmdList,
        stack: &mut TranslateStack,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        recursion_level: i32,
        detection: TryDetection,
    ) -> bool {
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

        let mut catch_commands: Vec<Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        for ex in &catched_exceptions {
            let mut st2 = stack.clone();
            st2.clear();
            let mut ex_item = ExceptionAvm2Item::new(ex.clone());
            // a finally here is a catch of any value
            ex_item.catch_all = ex.variable_name == 0 && ex.type_name == 0;
            st2.push(Box::new(ex_item));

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
                let data = borrowed
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .expect("avm2 local data");
                let mut copy = Avm2LocalData::from_other(data);
                copy.local_scope_stack = Rc::new(RefCell::new(
                    crate::graph::scope_stack::ScopeStack::allowing_empty(),
                ));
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
            let ret_cell = graph.print_graph_inner(
                &mut catch_cx,
                &mut st2,
                None,
                catch_part,
                Some(stop_part2),
                Some(stop_part_kind2),
                None,
                0,
            );
            let mut current_catch_commands = cmd_take_items(&ret_cell);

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
                && st2.peek().is_some_and(|peek| {
                    peek.as_any()
                        .downcast_ref::<IntegerValueAvm2Item>()
                        .is_some()
                })
            {
                st2.pop();
            }
            st2.finish_block(&mut current_catch_commands);

            let mut temp_exception_pos = 0usize;
            if current_catch_commands
                .first()
                .is_some_and(|item| item.as_any().downcast_ref::<WithAvm2Item>().is_some())
            {
                temp_exception_pos += 1;
            }
            while current_catch_commands.len() > temp_exception_pos
                && current_catch_commands[temp_exception_pos]
                    .as_any()
                    .downcast_ref::<SetTemporaryItem>()
                    .is_some_and(|set_temp| {
                        set_temp.value().is_some_and(|value| {
                            value
                                .get_not_coerced()
                                .as_any()
                                .downcast_ref::<ExceptionAvm2Item>()
                                .is_some()
                        })
                    })
            {
                current_catch_commands.remove(temp_exception_pos);
            }
            'loop_with: while current_catch_commands
                .first()
                .is_some_and(|item| item.as_any().downcast_ref::<WithAvm2Item>().is_some())
            {
                let with_scope_reg = current_catch_commands[0]
                    .as_any()
                    .downcast_ref::<WithAvm2Item>()
                    .and_then(|with_item| {
                        with_item
                            .scope
                            .as_any()
                            .downcast_ref::<LocalRegAvm2Item>()
                            .map(|local| local.reg_index)
                    });
                // Java reads w.scope's src before removing w.
                let with_scope_address = current_catch_commands[0]
                    .as_any()
                    .downcast_ref::<WithAvm2Item>()
                    .and_then(|with_item| with_item.scope.base().src.clone())
                    .map_or(0, |src| src.get_address());
                if let Some(reg_id) = with_scope_reg {
                    let scope_items: Vec<Box<dyn GraphTargetItem>> = {
                        let borrowed = cx.local_data.borrow();
                        borrowed
                            .as_any()
                            .downcast_ref::<Avm2LocalData>()
                            .map_or_default(|data| {
                                data.local_scope_stack
                                    .borrow()
                                    .items()
                                    .iter()
                                    .map(|item| item.clone_box())
                                    .collect()
                            })
                    };
                    let mut removed = false;
                    for item in &scope_items {
                        if let Some(with_object) =
                            item.as_any().downcast_ref::<WithObjectAvm2Item>()
                            && let Some(set_local) = with_object
                                .scope
                                .as_any()
                                .downcast_ref::<SetLocalAvm2Item>()
                            && set_local.reg_index == reg_id
                        {
                            current_catch_commands.remove(0);
                            let set_local_ip = {
                                let code = self.code.borrow();
                                let address = set_local
                                    .base()
                                    .src
                                    .as_ref()
                                    .map_or(0, |src| src.get_address());
                                code.adr2pos(address).unwrap_or(-1)
                            };
                            let get_local_ip = {
                                let code = self.code.borrow();
                                code.adr2pos(with_scope_address).unwrap_or(-1)
                            };
                            let borrowed = cx.local_data.borrow();
                            if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                                let mut usages = data.set_local_pos_to_get_local_pos.borrow_mut();
                                if let Some(set) = usages.get_mut(&set_local_ip) {
                                    set.remove(&get_local_ip);
                                }
                            }
                            removed = true;
                            break;
                        }
                    }
                    if removed {
                        continue 'loop_with;
                    }
                }
                break;
            }
            if current_catch_commands.last().is_some_and(|item| {
                item.as_any()
                    .downcast_ref::<SetLocalAvm2Item>()
                    .is_some_and(|set_local| set_local.reg_index == switched_reg)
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
                item.as_any()
                    .downcast_ref::<SetLocalAvm2Item>()
                    .is_some_and(|set_local| set_local.reg_index == switched_reg)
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
            cmd_extend_plain(current_ret, std::mem::take(&mut try_commands));
            return true;
        }

        if finally_as_unnamed {
            if let Some(finally_ex) = &finally_exception {
                catched_exceptions.push(finally_ex.clone());
            }
            catch_commands.push(std::mem::take(&mut finally_commands));
            finally_commands = Vec::new();
        }

        self.assemble_try_item(
            graph,
            cx,
            current_ret,
            stack,
            stop_part,
            stop_part_kind,
            recursion_level,
            AssemblyCtx {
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
        )
    }
}
