// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-print setup phase (split of
//! `check_try_finally` for the layout limit).

use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::print::print_state::PrintCx;
use crate::ir::Stmt;

use super::check_try_finally::FinallyCtx;

pub(super) struct FinallyPhaseResult {
    pub(super) finally_index: i32,
    pub(super) finally_exception: Option<ash_abc_core::structured::Exception>,
    pub(super) finally_commands: Vec<Stmt>,
    pub(super) finally_target_items: Vec<Stmt>,
    pub(super) inlined_finally: bool,
    pub(super) finally_as_unnamed: bool,
    pub(super) default_part: Option<GraphPartRef>,
    pub(super) after_part: Option<GraphPartRef>,
    pub(super) ex_after_part: Option<GraphPartRef>,
    pub(super) switch_part: Option<GraphPartRef>,
    pub(super) finally_try_target_part: Option<GraphPartRef>,
    pub(super) finally_part: Option<GraphPartRef>,
}

pub(super) fn phase_finally_setup(cx: &PrintCx<'_>, ctx: &mut FinallyCtx) -> FinallyPhaseResult {
    let finally_index = ctx.finally_index;
    let finally_exception = ctx.finally_exception.clone();
    let finally_commands = std::mem::take(&mut ctx.finally_commands);
    let finally_target_items = std::mem::take(&mut ctx.finally_target_items);
    let inlined_finally = ctx.inlined_finally;
    let finally_as_unnamed = ctx.finally_as_unnamed;
    let mut default_part = ctx.default_part.take();
    let after_part = ctx.after_part.take();
    let ex_after_part = ctx.ex_after_part.take();
    let switch_part = {
        let borrowed = cx.inputs.local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .and_then(|data| data.ignored_switches.get(&finally_index).cloned())
    };
    if switch_part.is_some() {
        let borrowed = cx.inputs.local_data.borrow();
        if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
            default_part = data.default_parts.get(&finally_index).cloned();
        }
    }
    {
        let mut borrowed = cx.inputs.local_data.borrow_mut();
        if let Some(data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() {
            data.finally_index_to_default_graph_part
                .insert(finally_index, default_part.clone());
        }
    }
    let finally_try_target_part = {
        let borrowed = cx.inputs.local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .and_then(|data| data.finally_target_parts.get(&finally_index).cloned())
    };
    let finally_part: Option<GraphPartRef> = if switch_part.is_some() {
        let borrowed = cx.inputs.local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .and_then(|data| data.finally_body_parts.get(&finally_index).cloned())
    } else {
        finally_try_target_part
            .as_ref()
            .and_then(|target| target.borrow().next_parts.first().cloned())
    };
    FinallyPhaseResult {
        finally_index,
        finally_exception,
        finally_commands,
        finally_target_items,
        inlined_finally,
        finally_as_unnamed,
        default_part,
        after_part,
        ex_after_part,
        switch_part,
        finally_try_target_part,
        finally_part,
    }
}
