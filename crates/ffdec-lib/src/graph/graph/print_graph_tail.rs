// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop-snapshot/label/precontinue helpers of `printGraph`
//! (split of `Graph.java`).

use crate::ir::node::Node;
use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_extend_plain, cmd_last, cmd_take_items};
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_state::{PrintCx, PrintState, format_address};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::stop_part_kind::StopPartKind;

impl Graph {
    pub(crate) fn snapshot_loop_data(
        state: &PrintState,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        ret: &CmdList,
        commands: &CmdList,
    ) -> LoopLocalData {
        LoopLocalData::new(
            Some(part.clone()),
            state.is_loop,
            state.loop_item.as_ref().map(|item| item.clone_box()),
            commands.clone(),
            state.li.as_ref().map(|item| item.clone_box()),
            state.current_loop.clone(),
            state.loop_type_found,
            state.do_while_candidate,
            state.precontinue_commands.clone(),
            stop_part.to_vec(),
            stop_part_kind.to_vec(),
            ret.clone(),
            state.s_pre_loop.clone(),
        )
    }

    /// Ensures a label for a visited part exists in its first
    /// code list (Java goto handling in `printGraph`).
    pub(crate) fn ensure_part_label(
        &self,
        cx: &mut PrintCx<'_>,
        part: &GraphPartRef,
        line_start: Option<&Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
    ) -> Option<String> {
        let Some(code) = &self.code else {
            return None;
        };
        let label_name = format!(
            "addr{}",
            format_address(code.pos2adr_allow(part.borrow().start, true))
        );
        let Some(((), first_code)) = cx
            .part_codes
            .iter()
            .find(|(known, _)| crate::graph::graph_part::part_eq(known, part))
            .map(|(_, list)| ((), list.clone()))
        else {
            return Some(label_name);
        };
        let first_pos: i32;
        {
            let mut borrowed = first_code.borrow_mut();
            let marked_pos = borrowed.index_of_part(part);
            if marked_pos >= 0 {
                first_pos = marked_pos;
            } else {
                first_pos = i32::try_from(borrowed.len()).unwrap_or(i32::MAX);
            }
            borrowed.clear_current_parts();
            borrowed.start_part(part.clone());
        }
        let existing_label = {
            let borrowed = first_code.borrow();
            let idx = usize::try_from(first_pos).unwrap_or(usize::MAX);
            borrowed
                .items()
                .get(idx)
                .and_then(|item| item.as_any().downcast_ref::<LabelItem>())
                .map(|label| label.label_name.clone())
        };
        if let Some(existing) = existing_label {
            return Some(existing);
        }
        let idx = usize::try_from(first_pos).unwrap_or(usize::MAX);
        first_code.borrow_mut().add_at(
            idx,
            Node::from_legacy(Box::new(LabelItem::new(
                self.dialect.clone(),
                None,
                line_start.cloned(),
                label_name.clone(),
            ))),
        );
        Some(label_name)
    }

    /// Precontinue walk for loop entry (Java inline phase of
    /// `printGraph`): translates the precontinue part with the
    /// loop continue as stop, detects do-while shape.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "Java printGraph precontinue working set, split by phase"
    )]
    pub(crate) fn walk_precontinue(
        &mut self,
        cx: &mut PrintCx<'_>,
        state: &mut PrintState,
        stop_part: &mut [GraphPartRef],
        stop_part_kind: &mut [StopPartKind],
        _line_start: Option<&Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
        recursion_level: i32,
    ) {
        let current = state.current_loop.clone().expect("checked by caller");
        let backup = current
            .borrow()
            .loop_pre_continue
            .clone()
            .expect("checked by caller");
        current.borrow_mut().loop_pre_continue = None;
        let mut stop2 = stop_part.to_vec();
        if let Some(cont) = current.borrow().loop_continue.clone() {
            stop2.push(cont);
        }
        let mut kinds2 = stop_part_kind.to_vec();
        kinds2.push(StopPartKind::Other);
        let loop_phases: Vec<i32> = cx.loops.iter().map(|l| l.borrow().phase).collect();
        let throw_backup: Vec<i32> = cx.throw_states.iter().map(|ts| ts.state).collect();
        let local_backup = {
            let borrowed = cx.local_data.borrow();
            self.backup_walked_local_data(&*borrowed)
        };
        let mut sub_visited: Vec<GraphPartRef> = Vec::new();
        let precontinue_commands = {
            let mut sub_cx = PrintCx {
                has_empty_stack_pops: cx.has_empty_stack_pops,
                found_gotos: cx.found_gotos,
                part_codes: cx.part_codes,
                part_code_pos: cx.part_code_pos,
                visited: &mut sub_visited,
                local_data: cx.local_data,
                all_parts: cx.all_parts,
                loops: cx.loops,
                throw_states: cx.throw_states,
                static_operation: cx.static_operation,
                path: cx.path,
            };
            let mut fresh_stack = self.create_translate_stack(cx.path);
            self.print_graph_inner(
                &mut sub_cx,
                &mut fresh_stack,
                None,
                Some(backup.clone()),
                Some(stop2),
                Some(kinds2),
                None,
                recursion_level + 1,
            )
        };
        current.borrow_mut().loop_pre_continue = Some(backup);
        {
            let mut items = cmd_take_items(&precontinue_commands);
            self.check_continue_at_the_end(&mut items, &current);
            cmd_extend_plain(&precontinue_commands, items);
        }
        state.precontinue_commands.clone_from(&precontinue_commands);

        let last_is_if = cmd_last(&precontinue_commands).is_some_and(|last| {
            last.as_any()
                .downcast_ref::<crate::graph::model::if_item::IfItem>()
                .is_some()
        });
        if last_is_if {
            let ifi = cmd_last(&precontinue_commands)
                .expect("checked")
                .as_any()
                .downcast_ref::<crate::graph::model::if_item::IfItem>()
                .expect("checked")
                .clone();
            let current_id = current.borrow().id;
            let has_break = |items: &[Box<dyn GraphTargetItem>]| {
                items.len() == 1
                    && items[0]
                        .as_any()
                        .downcast_ref::<BreakItem>()
                        .is_some_and(|br| br.loop_id == current_id)
            };
            let has_continue = |items: &[Box<dyn GraphTargetItem>]| {
                items.len() == 1
                    && items[0]
                        .as_any()
                        .downcast_ref::<ContinueItem>()
                        .is_some_and(|cnt| cnt.loop_id == current_id)
            };
            let mut ok = false;
            if has_break(&ifi.on_true) && has_continue(&ifi.on_false) {
                ok = true;
            }
            if has_continue(&ifi.on_true) && has_break(&ifi.on_false) {
                ok = true;
            }
            if ok {
                let borrowed = precontinue_commands.borrow();
                if !Self::contains_pop_items_nodes(borrowed.items()) {
                    state.do_while_candidate = true;
                }
            }
        }

        if !state.do_while_candidate {
            let has_block = precontinue_commands
                .borrow()
                .items()
                .iter()
                .any(|item| crate::graph::block::is_block_item(item.as_ref()));
            if has_block {
                current.borrow_mut().loop_pre_continue = None;
                precontinue_commands.borrow_mut().clear();
                for (idx, phase) in loop_phases.iter().enumerate() {
                    if let Some(loop_ref) = cx.loops.get(idx) {
                        loop_ref.borrow_mut().phase = *phase;
                    }
                }
                for (idx, state_value) in throw_backup.iter().enumerate() {
                    if let Some(ts) = cx.throw_states.get_mut(idx) {
                        ts.state = *state_value;
                    }
                }
                self.restore_walked_local_data(cx.local_data, local_backup);
            }
        }
    }
}
