// SPDX-License-Identifier: LGPL-3.0-or-later
//! Detection walk of `check_try_detect`
//! (split of `check_try.rs` for the layout
//! limit).

use std::rc::Rc;

use ash_abc_core::structured::{Exception, MethodBody};

use crate::abc::avm2_local_data::Avm2LocalData;
use ffdec_graph::GraphContext;
use ffdec_graph::graph_part::{GraphPartRef, part_eq};
use ffdec_graph::ir::print_arena::sl_take_items;
use ffdec_graph::print::print_graph::print_graph_with_cx;
use ffdec_graph::print::print_inputs::PrintGraphInnerInputs;
use ffdec_graph::print::print_state::PrintCx;
use ffdec_graph::reachability::common_part::get_most_common_part;
use ffdec_graph::stop_part_kind::StopPartKind;
use ffdec_graph::structure::make_graph::search_part;
use ffdec_graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::check_try::{CheckTryDetectInputs, TryDetection};
use super::check_try_finally::FinallyCtx;
use super::check_try_finally_print_inputs::CheckTryFinallyPrintInputs;

/// Mutable state of the try detection walk.
pub(super) struct TryDetectWalk<'a, 'b> {
    pub(super) owner: &'a Avm2Graph,
    pub(super) graph: &'a mut GraphContext,
    pub(super) cx: &'a mut PrintCx<'b>,
    pub(super) stack: &'a mut TranslateStack,
    pub(super) part: &'a GraphPartRef,
    pub(super) stop_part: &'a [GraphPartRef],
    pub(super) stop_part_kind: &'a [StopPartKind],
    pub(super) body: Rc<MethodBody>,
    pub(super) catched_ids_all: Vec<i32>,
    pub(super) finally_index: i32,
    pub(super) catched_exceptions: Vec<Exception>,
    pub(super) finally_exception: Option<Exception>,
    pub(super) switched_reg: i32,
    pub(super) catched_ids: Vec<i32>,
    pub(super) finally_commands: Vec<ffdec_graph::ir::Stmt>,
    pub(super) finally_target_items: Vec<ffdec_graph::ir::Stmt>,
    pub(super) try_commands: Vec<ffdec_graph::ir::Stmt>,
    pub(super) after_part: Option<GraphPartRef>,
    pub(super) catch_after_parts: Vec<GraphPartRef>,
    pub(super) ex_after_part: Option<GraphPartRef>,
}

impl<'a, 'b> TryDetectWalk<'a, 'b> {
    /// Runs the full detection phase.
    pub(super) fn run(
        owner: &'a Avm2Graph,
        args: CheckTryDetectInputs<'a, 'b>,
    ) -> Option<TryDetection> {
        let CheckTryDetectInputs {
            graph,
            cx,
            current_ret,
            stack,
            part,
            stop_part,
            stop_part_kind,
            recursion_level,
        } = args;
        let _ = current_ret;
        let _ = recursion_level;
        let body = owner.body.clone()?;
        let mut walk = Self {
            owner,
            graph,
            cx,
            stack,
            part,
            stop_part,
            stop_part_kind,
            body,
            catched_ids_all: Vec::new(),
            finally_index: 0,
            catched_exceptions: Vec::new(),
            finally_exception: None,
            switched_reg: 0,
            catched_ids: Vec::new(),
            finally_commands: Vec::new(),
            finally_target_items: Vec::new(),
            try_commands: Vec::new(),
            after_part: None,
            catch_after_parts: Vec::new(),
            ex_after_part: None,
        };
        walk.collect_ids()?;
        walk.record_parsed();
        walk.after_common();
        walk.after_fallback();
        walk.catch_after();
        walk.print_try_commands();
        Some(walk.run_finally_phase())
    }

    /// Borrowed catched ids + finally exception +
    /// switched register.
    fn collect_ids(&mut self) -> Option<()> {
        // Phase 1 (borrowed): catched ids + finally index.
        let (catched_ids_all, finally_index) = {
            let mut borrowed = self.cx.inputs.local_data.borrow_mut();
            let data = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>()?;
            let previously: Vec<i32> = data.parsed_exception_ids.clone();
            let (mut ids, finally_index) = self.owner.get_catched_exception_ids(
                self.graph,
                self.part,
                &previously,
                self.cx.output.loops,
                data,
                self.cx.inputs.all_parts,
            );
            if finally_index > -1 {
                ids.push(finally_index);
            }
            (ids, finally_index)
        };
        self.catched_ids_all = catched_ids_all;
        self.finally_index = finally_index;
        self.catched_exceptions = self
            .catched_ids_all
            .iter()
            .filter_map(|id| {
                self.body
                    .exceptions
                    .get(usize::try_from(*id).unwrap_or(usize::MAX))
                    .cloned()
            })
            .collect();
        self.finally_exception = if finally_index > -1 {
            self.body
                .exceptions
                .get(usize::try_from(finally_index).unwrap_or(usize::MAX))
                .cloned()
        } else {
            None
        };
        if self.catched_exceptions.is_empty() {
            return None;
        }
        self.switched_reg = if finally_index == -1 {
            -1
        } else {
            let borrowed = self.cx.inputs.local_data.borrow();
            borrowed
                .as_any()
                .downcast_ref::<Avm2LocalData>()
                .and_then(|data| data.switched_regs.get(&finally_index).copied())
                .unwrap_or(-1)
        };
        Some(())
    }

    /// Marks throw states, records parsed
    /// exceptions, removes the finally from the
    /// catch lists.
    fn record_parsed(&mut self) {
        // Java appends the finally exception to
        // catchedExceptions before recording parsed
        // exceptions, then removes one occurrence below.
        if let Some(finally_ex) = &self.finally_exception {
            self.catched_exceptions.push(finally_ex.clone());
        }
        // Mark throw states and record parsed exceptions.
        for throw_state in self.cx.inputs.throw_states.iter_mut() {
            if self.catched_ids_all.contains(&throw_state.exception_id) {
                throw_state.state = 1;
            }
            if throw_state.exception_id == self.finally_index {
                throw_state.state = 1;
            }
        }
        {
            let mut borrowed = self.cx.inputs.local_data.borrow_mut();
            if let Some(data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() {
                data.parsed_exceptions
                    .extend(self.catched_exceptions.iter().cloned());
                data.parsed_exception_ids
                    .extend(self.catched_ids_all.iter().copied());
            }
        }
        self.catched_ids = self.catched_ids_all.clone();
        if self.finally_exception.is_some() {
            // Java List.remove removes the first occurrence.
            if let Some(pos) = self
                .catched_exceptions
                .iter()
                .position(|ex| Some(ex) == self.finally_exception.as_ref())
            {
                self.catched_exceptions.remove(pos);
            }
            if let Some(pos) = self
                .catched_ids
                .iter()
                .position(|id| *id == self.finally_index)
            {
                self.catched_ids.remove(pos);
            }
            // Java appends finallyIndex again after the
            // addAll above (parsedExceptionIds only).
            let mut borrowed = self.cx.inputs.local_data.borrow_mut();
            if let Some(data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() {
                data.parsed_exception_ids.push(self.finally_index);
            }
        }
    }

    /// Most-common after-part search.
    fn after_common(&mut self) {
        let mut parts_to_cal_common: Vec<GraphPartRef> = vec![self.part.clone()];
        for ex in &self.catched_exceptions {
            let target_pos = {
                let code = self.owner.code.borrow();
                code.adr2pos(i64::from(ex.target_offset)).unwrap_or(-1)
            };
            if let Some(found) = search_part(self.graph, target_pos, self.cx.inputs.all_parts) {
                parts_to_cal_common.push(found);
            }
        }
        if parts_to_cal_common.len() > 1 {
            let borrowed = self.cx.inputs.local_data.borrow();
            if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                self.after_part = get_most_common_part(
                    self.graph,
                    data,
                    &parts_to_cal_common,
                    self.cx.output.loops,
                    self.cx.inputs.throw_states,
                    &[],
                );
            }
        }
    }

    /// Plain-catch try body print (no finally).
    fn print_try_commands(&mut self) {
        if self.finally_exception.is_some() {
            return;
        }
        let mut stop_part2: Vec<GraphPartRef> = self.stop_part.to_vec();
        let mut stop_part_kind2: Vec<StopPartKind> = self.stop_part_kind.to_vec();
        if let Some(after) = &self.after_part {
            stop_part2.push(after.clone());
            stop_part_kind2.push(StopPartKind::Other);
        }
        for el in self.cx.output.loops.iter() {
            // Enclosing print frames may hold a shared
            // borrow on this loop (Java fields); the
            // phase marking is best-effort then
            // (documented deviation).
            if let Ok(mut borrowed_loop) = el.try_borrow_mut()
                && borrowed_loop
                    .loop_continue
                    .as_ref()
                    .is_some_and(|cont| part_eq(cont, self.part))
                && borrowed_loop.phase == 1
            {
                // Special case: try inside loop. 4 is
                // immediately switched back to 1 inside
                // printGraph.
                borrowed_loop.phase = 4;
            }
        }
        let mut try_stack = self.stack.clone();
        let ret_cell = print_graph_with_cx(
            &mut *self.graph,
            &mut *self.cx,
            &mut try_stack,
            &PrintGraphInnerInputs {
                parent_in: None,
                part_in: Some(self.part.clone()),
                stop_part_in: Some(stop_part2),
                stop_part_kind_in: Some(stop_part_kind2),
                ret_in: None,
                recursion_level: 0,
            },
        );
        self.try_commands = sl_take_items(&ret_cell);
    }

    /// Finally printing + result assembly.
    fn run_finally_phase(mut self) -> TryDetection {
        let mut finally_ctx = FinallyCtx {
            finally_index: self.finally_index,
            finally_exception: self.finally_exception.clone(),
            try_commands: std::mem::take(&mut self.try_commands),
            finally_commands: std::mem::take(&mut self.finally_commands),
            finally_target_items: std::mem::take(&mut self.finally_target_items),
            inlined_finally: false,
            finally_as_unnamed: false,
            default_part: None,
            finally_part: None,
            after_part: self.after_part.clone(),
            ex_after_part: self.ex_after_part.clone(),
        };
        if self.finally_exception.is_some() {
            self.owner
                .check_try_finally_print(CheckTryFinallyPrintInputs {
                    graph: &mut *self.graph,
                    cx: &mut *self.cx,
                    stack: &mut *self.stack,
                    part: self.part,
                    stop_part: self.stop_part,
                    stop_part_kind: self.stop_part_kind,
                    ctx: &mut finally_ctx,
                });
        }
        // Restore unconditionally: on the plain-catch
        // path (no finally exception) the context was
        // never run and still holds the taken locals
        // (Java keeps `tryCommands` in a plain local).
        TryDetection {
            catched_exceptions: self.catched_exceptions,
            catched_ids: self.catched_ids,
            finally_exception: self.finally_exception,
            finally_index: self.finally_index,
            switched_reg: self.switched_reg,
            try_commands: finally_ctx.try_commands,
            finally_commands: finally_ctx.finally_commands,
            finally_target_items: finally_ctx.finally_target_items,
            inlined_finally: finally_ctx.inlined_finally,
            finally_as_unnamed: finally_ctx.finally_as_unnamed,
            default_part: finally_ctx.default_part,
            finally_part: finally_ctx.finally_part,
            ex_after_part: finally_ctx.ex_after_part,
            after_part: finally_ctx.after_part,
            catch_after_parts: self.catch_after_parts,
        }
    }
}
