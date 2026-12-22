// SPDX-License-Identifier: LGPL-3.0-or-later
//! `checkTry` split of `AVM2Graph` (part A:
//! catched-exception detection, after-part search,
//! try/finally command printing). Part B (catch
//! printing + assembly) lives in `check_try_catch`.
//! Java's aliased `AVM2LocalData` reference ports as
//! short `RefCell` borrows of the shared cell at
//! each phase (no borrow is held across nested
//! `printGraph` calls).

use crate::flash::abc::avm2::graph::avm2_graph::check_try_finally_args::CheckTryFinallyPrintArgs;
use crate::graph::graph::print_graph_args::PrintGraphInnerArgs;
use ash_abc_core::structured::Exception;

use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_take_items};

use super::Avm2Graph;
use super::check_try_finally::FinallyCtx;
use crate::graph::graph::common_part::get_most_common_part;
use crate::graph::graph::make_graph::search_part;
use crate::graph::graph::print_graph::print_graph_inner;

/// Detection-phase results handed to the catch/
/// assembly phase (Java `checkTry` locals).
pub(super) struct TryDetection {
    /// Catched exceptions excluding the finally (Java
    /// `catchedExceptions` after removal).
    pub(super) catched_exceptions: Vec<Exception>,
    /// Catched exception ids aligned with the above.
    pub(super) catched_ids: Vec<i32>,
    /// Finally exception, if any.
    pub(super) finally_exception: Option<Exception>,
    /// Finally index (-1 when none).
    pub(super) finally_index: i32,
    /// Switched register for the finally dispatch.
    pub(super) switched_reg: i32,
    /// Try commands (Java `tryCommands`).
    pub(super) try_commands: Vec<crate::ir::Stmt>,
    /// Finally commands (Java `finallyCommands`).
    pub(super) finally_commands: Vec<crate::ir::Stmt>,
    /// Finally target items (Java
    /// `finallyTargetItems`, inlined-finally body).
    pub(super) finally_target_items: Vec<crate::ir::Stmt>,
    /// Inlined-finally flag.
    pub(super) inlined_finally: bool,
    /// Finally-as-unnamed-exception flag.
    pub(super) finally_as_unnamed: bool,
    /// Default part of the finally switch.
    pub(super) default_part: Option<GraphPartRef>,
    /// Finally body part.
    pub(super) finally_part: Option<GraphPartRef>,
    /// Part after the exception region (Java
    /// `exAfterPart`).
    pub(super) ex_after_part: Option<GraphPartRef>,
    /// Part after everything (Java `afterPart`).
    pub(super) after_part: Option<GraphPartRef>,
    /// Catch-after parts (Java `catchAfterParts`).
    pub(super) catch_after_parts: Vec<GraphPartRef>,
}

/// Arguments for [`check_try_detect`].
pub(super) struct CheckTryDetectArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub current_ret: &'a4 StmtList,
    pub stack: &'a5 mut TranslateStack,
    pub part: &'a6 GraphPartRef,
    pub stop_part: &'a7 [GraphPartRef],
    pub stop_part_kind: &'a8 [StopPartKind],
    pub recursion_level: i32,
}

impl Avm2Graph {
    /// Java `checkPartOutput` → `checkTry` (part A:
    /// detection through finally printing; returns
    /// `None` when no try applies — Java `false`).
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    #[must_use]
    pub(super) fn check_try_detect(
        &self,
        args: CheckTryDetectArgs<'_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> Option<TryDetection> {
        let CheckTryDetectArgs {
            graph,
            cx,
            current_ret,
            stack,
            part,
            stop_part,
            stop_part_kind,
            recursion_level: _recursion_level,
        } = args;
        let _ = current_ret;
        let body = self.body.clone()?;
        // Phase 1 (borrowed): catched ids + finally index.
        let (catched_ids_all, finally_index) = {
            let mut borrowed = cx.local_data.borrow_mut();
            let data = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>()?;
            let previously: Vec<i32> = data.parsed_exception_ids.clone();
            let (mut ids, finally_index) = self.get_catched_exception_ids(
                graph,
                part,
                &previously,
                cx.loops,
                data,
                cx.all_parts,
            );
            if finally_index > -1 {
                ids.push(finally_index);
            }
            (ids, finally_index)
        };
        let mut catched_exceptions: Vec<Exception> = catched_ids_all
            .iter()
            .filter_map(|id| {
                body.exceptions
                    .get(usize::try_from(*id).unwrap_or(usize::MAX))
                    .cloned()
            })
            .collect();
        let finally_exception = if finally_index > -1 {
            body.exceptions
                .get(usize::try_from(finally_index).unwrap_or(usize::MAX))
                .cloned()
        } else {
            None
        };
        if catched_exceptions.is_empty() {
            return None;
        }
        let switched_reg = if finally_index == -1 {
            -1
        } else {
            let borrowed = cx.local_data.borrow();
            borrowed
                .as_any()
                .downcast_ref::<Avm2LocalData>()
                .and_then(|data| data.switched_regs.get(&finally_index).copied())
                .unwrap_or(-1)
        };

        // Java appends the finally exception to
        // catchedExceptions before recording parsed
        // exceptions, then removes one occurrence below.
        if let Some(finally_ex) = &finally_exception {
            catched_exceptions.push(finally_ex.clone());
        }

        // Mark throw states and record parsed exceptions.
        for throw_state in cx.throw_states.iter_mut() {
            if catched_ids_all.contains(&throw_state.exception_id) {
                throw_state.state = 1;
            }
            if throw_state.exception_id == finally_index {
                throw_state.state = 1;
            }
        }
        {
            let mut borrowed = cx.local_data.borrow_mut();
            if let Some(data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() {
                data.parsed_exceptions
                    .extend(catched_exceptions.iter().cloned());
                data.parsed_exception_ids
                    .extend(catched_ids_all.iter().copied());
            }
        }
        let mut catched_ids: Vec<i32> = catched_ids_all.clone();

        if finally_exception.is_some() {
            // Java List.remove removes the first occurrence.
            if let Some(pos) = catched_exceptions
                .iter()
                .position(|ex| Some(ex) == finally_exception.as_ref())
            {
                catched_exceptions.remove(pos);
            }
            if let Some(pos) = catched_ids.iter().position(|id| *id == finally_index) {
                catched_ids.remove(pos);
            }
            // Java appends finallyIndex again after the
            // addAll above (parsedExceptionIds only).
            let mut borrowed = cx.local_data.borrow_mut();
            if let Some(data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() {
                data.parsed_exception_ids.push(finally_index);
            }
        }

        let mut finally_commands: Vec<crate::ir::Stmt> = Vec::new();
        let mut finally_target_items: Vec<crate::ir::Stmt> = Vec::new();
        let mut try_commands: Vec<crate::ir::Stmt> = Vec::new();

        // afterPart search.
        let mut after_part: Option<GraphPartRef> = None;
        {
            let mut parts_to_cal_common: Vec<GraphPartRef> = vec![part.clone()];
            for ex in &catched_exceptions {
                let target_pos = {
                    let code = self.code.borrow();
                    code.adr2pos(i64::from(ex.target_offset)).unwrap_or(-1)
                };
                if let Some(found) = search_part(graph, target_pos, cx.all_parts) {
                    parts_to_cal_common.push(found);
                }
            }
            if parts_to_cal_common.len() > 1 {
                let borrowed = cx.local_data.borrow();
                if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                    after_part = get_most_common_part(
                        graph,
                        data,
                        &parts_to_cal_common,
                        cx.loops,
                        cx.throw_states,
                        &[],
                    );
                }
            }
        }
        if !catched_exceptions.is_empty() && after_part.is_none() {
            let first = catched_exceptions[0].clone();
            let borrowed = cx.local_data.borrow();
            if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                // `data` borrow must end before the &mut graph
                // reachability walk copies it; scope the call.
                let data_copy = Avm2LocalData::from_other(data);
                drop(borrowed);
                after_part = self.search_first_part_outside_try_catch(
                    graph,
                    &data_copy,
                    &first,
                    cx.loops,
                    cx.all_parts,
                );
                let in_finally_bodies = {
                    let borrowed2 = cx.local_data.borrow();
                    borrowed2
                        .as_any()
                        .downcast_ref::<Avm2LocalData>()
                        .is_some_and(|data2| {
                            data2.finally_body_parts.values().any(|candidate| {
                                after_part
                                    .as_ref()
                                    .is_some_and(|after| part_eq(candidate, after))
                            })
                        })
                };
                if in_finally_bodies {
                    after_part = None;
                }
            }
        }
        let mut catch_after_parts: Vec<GraphPartRef> = Vec::new();
        if after_part.is_none() {
            for (idx, _ex) in catched_exceptions.iter().enumerate() {
                let e_id = catched_ids.get(idx).copied().unwrap_or(-1);
                for throw_state in cx.throw_states.iter() {
                    if throw_state.exception_id == e_id
                        && let Some(target) = &throw_state.target_part
                        && let Some(possible_after) =
                            super::throw_state_helpers::find_nearest_part_outside_catch(
                                target,
                                &throw_state.catch_parts,
                            )
                        && !contains_part(stop_part, &possible_after)
                    {
                        catch_after_parts.push(possible_after);
                    }
                }
            }
            if catch_after_parts.len() == 1 {
                after_part = catch_after_parts.first().cloned();
            } else if catch_after_parts.len() > 1 {
                let borrowed = cx.local_data.borrow();
                if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                    after_part = get_most_common_part(
                        graph,
                        data,
                        &catch_after_parts.clone(),
                        cx.loops,
                        cx.throw_states,
                        stop_part,
                    );
                }
            }
        }
        if after_part
            .as_ref()
            .is_some_and(|after| part_eq(after, part))
        {
            after_part = None;
        }
        let mut ex_after_part = after_part.clone();

        if finally_exception.is_none() {
            let mut stop_part2: Vec<GraphPartRef> = stop_part.to_vec();
            let mut stop_part_kind2: Vec<StopPartKind> = stop_part_kind.to_vec();
            if let Some(after) = &after_part {
                stop_part2.push(after.clone());
                stop_part_kind2.push(StopPartKind::Other);
            }
            for el in cx.loops.iter() {
                // Enclosing print frames may hold a shared
                // borrow on this loop (Java fields); the
                // phase marking is best-effort then
                // (documented deviation).
                if let Ok(mut borrowed_loop) = el.try_borrow_mut()
                    && borrowed_loop
                        .loop_continue
                        .as_ref()
                        .is_some_and(|cont| part_eq(cont, part))
                    && borrowed_loop.phase == 1
                {
                    // Special case: try inside loop. 4 is
                    // immediately switched back to 1 inside
                    // printGraph.
                    borrowed_loop.phase = 4;
                }
            }
            let mut try_stack = stack.clone();
            let ret_cell = print_graph_inner(PrintGraphInnerArgs {
                graph,
                cx,
                stack_in: &mut try_stack,
                parent_in: None,
                part_in: Some(part.clone()),
                stop_part_in: Some(stop_part2),
                stop_part_kind_in: Some(stop_part_kind2),
                ret_in: None,
                recursion_level: 0,
            });
            try_commands = sl_take_items(&ret_cell);
        }

        let mut finally_ctx = FinallyCtx {
            finally_index,
            finally_exception: finally_exception.clone(),
            try_commands: std::mem::take(&mut try_commands),
            finally_commands: std::mem::take(&mut finally_commands),
            finally_target_items: std::mem::take(&mut finally_target_items),
            inlined_finally: false,
            finally_as_unnamed: false,
            default_part: None,
            finally_part: None,
            after_part: after_part.clone(),
            ex_after_part: ex_after_part.clone(),
        };
        if finally_exception.is_some() {
            self.check_try_finally_print(CheckTryFinallyPrintArgs {
                graph,
                cx,
                stack,
                part,
                stop_part,
                stop_part_kind,
                ctx: &mut finally_ctx,
            });
        }
        // Restore unconditionally: on the plain-catch
        // path (no finally exception) the context was
        // never run and still holds the taken locals
        // (Java keeps `tryCommands` in a plain local).
        try_commands = finally_ctx.try_commands;
        finally_commands = finally_ctx.finally_commands;
        finally_target_items = finally_ctx.finally_target_items;
        let inlined_finally = finally_ctx.inlined_finally;
        let finally_as_unnamed = finally_ctx.finally_as_unnamed;
        let default_part = finally_ctx.default_part;
        let finally_part = finally_ctx.finally_part;
        after_part = finally_ctx.after_part;
        ex_after_part = finally_ctx.ex_after_part;

        Some(TryDetection {
            catched_exceptions,
            catched_ids,
            finally_exception,
            finally_index,
            switched_reg,
            try_commands,
            finally_commands,
            finally_target_items,
            inlined_finally,
            finally_as_unnamed,
            default_part,
            finally_part,
            ex_after_part,
            after_part,
            catch_after_parts,
        })
    }
}
