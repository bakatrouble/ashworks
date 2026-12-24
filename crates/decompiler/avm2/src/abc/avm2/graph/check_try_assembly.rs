// SPDX-License-Identifier: LGPL-3.0-or-later
//! Try-item assembly split of `checkTry` part B:
//! `Try` statement construction, nested-try merge,
//! continue merging, and the after-part print.
//! Step-7 flip onto IR statements.

use ffdec_graph::print::print_inputs::PrintGraphInnerInputs;
use std::collections::HashMap;

use ash_abc_core::structured::Exception;

use crate::abc::avm2::model::clauses::exception_avm2_item::{
    exception_type_name, exception_var_name,
};
use crate::abc::avm2_local_data::Avm2LocalData;
use ffdec_graph::GraphContext;
use ffdec_graph::graph_part::GraphPartRef;
use ffdec_graph::ir::print_arena::{StmtList, sl_push};
use ffdec_graph::ir::{Catch, Stmt};
use ffdec_graph::model::any_item::AnyItem;
use ffdec_graph::print::print_state::{PrintCx, is_exit_stmt};
use ffdec_graph::stop_part_kind::StopPartKind;
use ffdec_graph::translate_stack::TranslateStack;

use ffdec_graph::ir::process_ifs::process_ifs;
use ffdec_graph::item_arena::alloc_current;
use ffdec_graph::print::print_graph::print_graph_with_cx;

/// Assembly inputs (Java `checkTry` locals).
pub(super) struct AssemblyCtx {
    /// Try commands.
    pub(super) try_commands: Vec<Stmt>,
    /// Catched exceptions (finally may be appended
    /// by the caller for unnamed finally).
    pub(super) catched_exceptions: Vec<Exception>,
    /// Catch commands.
    pub(super) catch_commands: Vec<Vec<Stmt>>,
    /// Finally commands.
    pub(super) finally_commands: Vec<Stmt>,
    /// Finally target items (inlined finally body).
    pub(super) finally_target_items: Vec<Stmt>,
    /// Finally exception, if any.
    pub(super) finally_exception: Option<Exception>,
    /// Finally index (-1 when none).
    pub(super) finally_index: i32,
    /// Inlined-finally flag.
    pub(super) inlined_finally: bool,
    /// Finally-as-unnamed-exception flag.
    pub(super) finally_as_unnamed: bool,
    /// Part after the whole try construct.
    pub(super) after_part: Option<GraphPartRef>,
}

/// Builds catch clauses from exceptions + bodies
/// (naming mirrors the IR converter).
fn build_catches(cx: &PrintCx<'_>, exceptions: &[Exception], bodies: &[Vec<Stmt>]) -> Vec<Catch> {
    let ld = cx.inputs.ir_ld();
    let fin_catch_name = String::new();
    exceptions
        .iter()
        .enumerate()
        .map(|(index, exception)| {
            let mut var = exception_var_name(exception, &ld.shared, &ld.state);
            if var.is_empty() {
                var.clone_from(&fin_catch_name);
            }
            Catch {
                var,
                ty: exception_type_name(exception, &ld.shared, &ld.state),
                body: bodies.get(index).cloned().unwrap_or_default(),
            }
        })
        .collect()
}

/// Arguments for [`assemble_try_item`].
pub(super) struct AssembleTryItemInputs<'a, 'b> {
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub current_ret: &'a StmtList,
    pub stack: &'a mut TranslateStack,
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub recursion_level: i32,
    pub ctx: AssemblyCtx,
}

/// Rewraps the try statement for an inlined finally.
fn rewrap_inlined_finally(
    cx: &PrintCx<'_>,
    try_stmt: &mut Stmt,
    finally_target_items: &mut Vec<Stmt>,
    finally_exception: Option<&Exception>,
    catched_exceptions: &[Exception],
) {
    let parent_catch_commands = vec![std::mem::take(finally_target_items)];
    let parent_catched: Vec<Exception> = finally_exception.cloned().into_iter().collect();
    let parent_try_commands = if catched_exceptions.is_empty()
        && matches!(&*try_stmt, Stmt::Try { finally, .. } if finally.as_ref().is_none_or(Vec::is_empty))
    {
        match try_stmt {
            Stmt::Try { body, .. } => std::mem::take(body),
            _ => vec![try_stmt.clone()],
        }
    } else {
        vec![try_stmt.clone()]
    };
    *try_stmt = Stmt::Try {
        body: parent_try_commands,
        catches: build_catches(cx, &parent_catched, &parent_catch_commands),
        finally: Some(Vec::new()),
    };
}

/// Merges a lone nested try with this finally.
fn merge_lone_nested_try(try_stmt: &mut Stmt) {
    let inner_is_try = matches!(&*try_stmt, Stmt::Try { body, .. } if body.len() == 1 && matches!(body[0], Stmt::Try { .. }));
    let catches_empty = matches!(&*try_stmt, Stmt::Try { catches, .. } if catches.is_empty());
    let finally_nonempty =
        matches!(&*try_stmt, Stmt::Try { finally: Some(f), .. } if !f.is_empty());
    if !(catches_empty && finally_nonempty && inner_is_try) {
        return;
    }
    let sub_finally_empty = match &*try_stmt {
        Stmt::Try { body, .. } => match &body[0] {
            Stmt::Try { finally, .. } => finally.as_ref().is_none_or(Vec::is_empty),
            _ => false,
        },
        _ => false,
    };
    if !sub_finally_empty {
        return;
    }
    let sub_try = match &*try_stmt {
        Stmt::Try { body, .. } => body[0].clone(),
        _ => return,
    };
    let moved_finally = match try_stmt {
        Stmt::Try { finally, .. } => finally.take(),
        _ => None,
    };
    let Stmt::Try {
        body: sub_body,
        catches: sub_catches,
        ..
    } = sub_try
    else {
        return;
    };
    *try_stmt = Stmt::Try {
        body: sub_body,
        catches: sub_catches,
        finally: moved_finally,
    };
}

/// Processes ifs in the try body, finally, and catches.
fn process_try_branches(try_stmt: &mut Stmt, do_not_process_ifs: bool) {
    if let Stmt::Try { body, .. } = try_stmt {
        process_ifs(body, do_not_process_ifs);
    }
    if let Stmt::Try {
        finally: Some(finally_commands),
        ..
    } = try_stmt
    {
        process_ifs(finally_commands, do_not_process_ifs);
    }
    if let Stmt::Try { catches, .. } = try_stmt {
        for catch in catches.iter_mut() {
            process_ifs(&mut catch.body, do_not_process_ifs);
        }
    }
}

/// Mutable references to the try body and catch bodies.
fn try_block_refs(try_stmt: &mut Stmt) -> Vec<&mut Vec<Stmt>> {
    let mut blocks: Vec<&mut Vec<Stmt>> = Vec::new();
    if let Stmt::Try { body, catches, .. } = try_stmt {
        blocks.push(body);
        for catch in catches.iter_mut() {
            blocks.push(&mut catch.body);
        }
    }
    blocks
}

/// Whether every block ends in an exit/continue/break/goto.
fn try_blocks_all_exit(blocks: &[&mut Vec<Stmt>]) -> bool {
    for block in blocks {
        if block.is_empty() {
            return false;
        }
        let last = &block[block.len() - 1];
        if !(is_exit_stmt(last)
            || matches!(
                last,
                Stmt::Continue { .. } | Stmt::Break { .. } | Stmt::Goto { .. }
            ))
        {
            return false;
        }
    }
    true
}

/// Pops the most common trailing continue from every block;
/// the caller pushes it after the try statement (Java adds
/// the try item first, then the merged continue).
fn pop_max_continue(mut blocks: Vec<&mut Vec<Stmt>>) -> Option<Stmt> {
    let mut loop_id_to_cnt_count: HashMap<i64, i32> = HashMap::new();
    let mut max_count_cnt: Option<Stmt> = None;
    let mut max_count: i32 = 0;
    for block in &blocks {
        let last = &block[block.len() - 1];
        if let Stmt::Continue { loop_id, .. } = last {
            let entry = loop_id_to_cnt_count.entry(*loop_id).or_insert(0);
            *entry += 1;
            if *entry > max_count {
                max_count = *entry;
                max_count_cnt = Some(last.clone());
            }
        }
    }
    if let Some(max_item) = max_count_cnt {
        let max_loop_id = match &max_item {
            Stmt::Continue { loop_id, .. } => *loop_id,
            _ => 0,
        };
        for block in &mut blocks {
            if block.last().is_some_and(
                |last| matches!(last, Stmt::Continue { loop_id, .. } if *loop_id == max_loop_id),
            ) {
                block.pop();
            }
        }
        return Some(max_item);
    }
    None
}

/// Assembles the try item and prints the
/// after part (Java `checkTry` tail).
#[must_use]
pub(super) fn assemble_try_item(args: AssembleTryItemInputs) -> bool {
    let AssembleTryItemInputs {
        graph,
        cx,
        current_ret,
        stack,
        stop_part,
        stop_part_kind,
        recursion_level,
        ctx,
    } = args;
    let AssemblyCtx {
        try_commands,
        catched_exceptions,
        catch_commands,
        finally_commands,
        mut finally_target_items,
        finally_exception,
        finally_index,
        inlined_finally,
        finally_as_unnamed,
        after_part,
    } = ctx;
    let _ = finally_as_unnamed;
    let mut try_stmt = Stmt::Try {
        body: try_commands,
        catches: build_catches(cx, &catched_exceptions, &catch_commands),
        finally: Some(finally_commands),
    };
    if inlined_finally {
        rewrap_inlined_finally(
            cx,
            &mut try_stmt,
            &mut finally_target_items,
            finally_exception.as_ref(),
            &catched_exceptions,
        );
    }
    merge_lone_nested_try(&mut try_stmt);
    //----- Merge continues from catches/try BEGIN
    process_try_branches(&mut try_stmt, graph.do_not_process_ifs);
    let blocks = try_block_refs(&mut try_stmt);
    let merged_continue = if try_blocks_all_exit(&blocks) {
        pop_max_continue(blocks)
    } else {
        None
    };
    //----- Merge continues from catches/try END

    sl_push(current_ret, try_stmt);
    if let Some(cont) = merged_continue {
        sl_push(current_ret, cont);
    }

    if let Some(after) = &after_part {
        let double_push = {
            let borrowed = cx.inputs.local_data.borrow();
            borrowed
                .as_any()
                .downcast_ref::<Avm2LocalData>()
                .is_some_and(|data| {
                    data.finally_indices_with_double_push
                        .contains(&finally_index)
                })
        };
        if double_push {
            stack.push(alloc_current(Box::new(AnyItem::new())));
        }
        let after_clone = after.clone();
        print_graph_with_cx(
            graph,
            cx,
            stack,
            &PrintGraphInnerInputs {
                parent_in: None,
                part_in: Some(after_clone),
                stop_part_in: Some(stop_part.to_vec()),
                stop_part_kind_in: Some(stop_part_kind.to_vec()),
                ret_in: Some(current_ret.clone()),
                recursion_level,
            },
        );
    }
    true
}
