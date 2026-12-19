// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop-snapshot/label/precontinue helpers of `printGraph`
//! (split of `Graph.java`; step-7 flip onto `StmtList`).

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_state::{PrintCx, PrintState, format_address, is_block_stmt};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::ir::Stmt;
use crate::ir::print_arena::{StmtList, sl_extend_plain, sl_last, sl_take_items};

impl Graph {
    pub(crate) fn snapshot_loop_data(
        state: &PrintState,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        ret: &StmtList,
        commands: &StmtList,
    ) -> LoopLocalData {
        LoopLocalData::new(
            Some(part.clone()),
            state.is_loop,
            state.loop_item.clone(),
            commands.clone(),
            state.li.clone(),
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
        _line_start: Option<&Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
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
            match borrowed.items().get(idx) {
                Some(Stmt::Label(name)) => Some(name.to_string()),
                _ => None,
            }
        };
        if let Some(existing) = existing_label {
            return Some(existing);
        }
        let idx = usize::try_from(first_pos).unwrap_or(usize::MAX);
        first_code
            .borrow_mut()
            .add_at(idx, Stmt::Label(Rc::from(label_name.as_str())));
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
        let current_id = current.borrow().id;
        {
            let mut items = sl_take_items(&precontinue_commands);
            crate::ir::process_ifs::check_continue_at_the_end(&mut items, current_id);
            sl_extend_plain(&precontinue_commands, items);
        }
        state.precontinue_commands.clone_from(&precontinue_commands);

        let last_if = match sl_last(&precontinue_commands) {
            Some(Stmt::If { then_, els, .. }) => Some((then_, els)),
            _ => None,
        };
        if let Some((on_true, on_false)) = last_if {
            let has_break = |items: &[Stmt]| {
                items.len() == 1
                    && matches!(&items[0], Stmt::Break { loop_id, .. } if *loop_id == current_id)
            };
            let has_continue = |items: &[Stmt]| {
                items.len() == 1
                    && matches!(&items[0], Stmt::Continue { loop_id, .. } if *loop_id == current_id)
            };
            let mut ok = false;
            if has_break(&on_true) && has_continue(&on_false) {
                ok = true;
            }
            if has_continue(&on_true) && has_break(&on_false) {
                ok = true;
            }
            if ok {
                let borrowed = precontinue_commands.borrow();
                if !Self::contains_pop_items_stmt(borrowed.items()) {
                    state.do_while_candidate = true;
                }
            }
        }

        if !state.do_while_candidate {
            let has_block = precontinue_commands
                .borrow()
                .items()
                .iter()
                .any(is_block_stmt);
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
