// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-selector save removal split of
//! `AVM2Graph` (Java `removeFinallySelectorSaves` /
//! `isFinallySelectorRestore`).

use crate::flash::abc::avm2::graph::avm2_graph::check_try::CheckTryDetectArgs;
use crate::flash::abc::avm2::graph::avm2_graph::check_try_catch::CheckTryCatchArgs;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::{PrintCx, is_block_stmt};
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::StmtList;
use crate::ir::{ExprKind, Stmt};

use super::Avm2Graph;
use super::finally_switch_helpers::{find_finally_selector_switch, stack_pos};

/// Removes saves of the hidden finally selector
/// around nested try blocks (Java
/// `removeFinallySelectorSaves`).
pub(super) fn remove_finally_selector_saves(
    owner: &Avm2Graph,
    graph: &GraphContext,
    commands: &mut Vec<Stmt>,
    local_data: &Avm2LocalData,
    switch_part: &GraphPartRef,
    all_parts: &[GraphPartRef],
) {
    let mut i = 0usize;
    while i < commands.len() {
        let mut remove_current = false;
        if is_block_stmt(&commands[i]) {
            for sub in commands[i].subs_mut() {
                remove_finally_selector_saves(
                    owner,
                    graph,
                    sub,
                    local_data,
                    switch_part,
                    all_parts,
                );
            }
        } else if let Stmt::AssignLocal {
            reg,
            value: Some(value),
            ..
        } = &commands[i]
            && matches!(strip_coerce(value).kind, ExprKind::Pop(None, _))
        {
            // The save IP keys on the setlocal's source
            // instruction address, which IR statements do
            // not carry; the removal never fires in the
            // flip (see the check_switch seam note).
            let save_ip = -1;
            let usages = local_data.get_set_local_usages(save_ip);
            if usages.len() == 1
                && stack_pos(local_data, usize::try_from(save_ip).unwrap_or(0))
                    == stack_pos(
                        local_data,
                        usize::try_from(switch_part.borrow().end).unwrap_or(0),
                    )
                && is_finally_selector_restore(
                    owner,
                    graph,
                    usages.iter().next().copied().unwrap_or(-1),
                    *reg,
                    switch_part,
                    all_parts,
                )
            {
                remove_current = true;
            }
        }
        if remove_current {
            commands.remove(i);
        } else {
            i += 1;
        }
    }
}

/// Strip coerce wrappers (Java `getNotCoerced`).
fn strip_coerce(expr: &crate::ir::ExprRef) -> crate::ir::ExprRef {
    match &expr.kind {
        ExprKind::Coerce { value, .. } => strip_coerce(value),
        _ => expr.clone(),
    }
}

/// Whether a saved local is read only to feed the
/// known finally dispatch (Java
/// `isFinallySelectorRestore`).
fn is_finally_selector_restore(
    owner: &Avm2Graph,
    graph: &GraphContext,
    read_ip: i32,
    register: i32,
    switch_part: &GraphPartRef,
    all_parts: &[GraphPartRef],
) -> bool {
    let code = owner.code.borrow();
    find_finally_selector_switch(graph, &code.code, read_ip, register, all_parts)
        .is_some_and(|found| part_eq(&found, switch_part))
}

/// Arguments for [`check_part_output_hook`].
pub(super) struct CheckPartOutputHookArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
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
    /// Java `checkPartOutput` hook body (detect, then
    /// catch printing).
    #[must_use]
    pub(super) fn check_part_output_hook(
        &self,
        args: CheckPartOutputHookArgs<'_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> bool {
        let CheckPartOutputHookArgs {
            graph,
            cx,
            current_ret,
            stack,
            part,
            stop_part,
            stop_part_kind,
            recursion_level,
        } = args;
        let Some(detection) = self.check_try_detect(CheckTryDetectArgs {
            graph,
            cx,
            current_ret,
            stack,
            part,
            stop_part,
            stop_part_kind,
            recursion_level,
        }) else {
            return false;
        };
        self.check_try_catch(CheckTryCatchArgs {
            graph,
            cx,
            current_ret,
            stack,
            stop_part,
            stop_part_kind,
            recursion_level,
            detection,
        })
    }
}
