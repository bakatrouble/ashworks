// SPDX-License-Identifier: LGPL-3.0-or-later
//! Frame-loaded flag-name state capture for the
//! IR boundary (AS2 seam): the reserved
//! name set behind `allocateFrameLoadedFlag`.
//! The branch resolution itself lives in
//! `ir::final_process::as2::frame`.

use ffdec_graph::ir::{ExprKind, ExprRef, Lit, Stmt};

use super::ActionGraph;
use ffdec_graph::final_process_local_data::FinalProcessLocalData;
use ffdec_graph::ir::query::children;

/// Collects direct string constants under a statement
/// tree (Java allocateFrameLoadedFlag visitor).
pub(super) fn collect_direct_strings_stmt(
    list: &[Stmt],
    reserved: &mut std::collections::HashSet<String>,
) {
    fn collect_expr(expr: &ExprRef, reserved: &mut std::collections::HashSet<String>) {
        if let ExprKind::Lit(Lit::Str(text)) = &expr.kind {
            reserved.insert(text.to_string());
        }
        for child in children(expr) {
            collect_expr(&child, reserved);
        }
    }
    fn walk(stmt: &Stmt, reserved: &mut std::collections::HashSet<String>) {
        for expr in stmt.direct_exprs() {
            collect_expr(&expr, reserved);
        }
        for sub in stmt.subs() {
            for child in sub {
                walk(child, reserved);
            }
        }
    }
    for stmt in list {
        walk(stmt, reserved);
    }
}

impl ActionGraph {
    /// Copies the AS2 final-process state (max temp
    /// index, frame-loaded reserved names, register
    /// reads) into captured final-process data for the
    /// IR boundary (AS2 seam).
    pub fn capture_final_extras(&self, data: &mut FinalProcessLocalData) {
        data.as2_max_temp_index = *self.max_temp_index.borrow();
        if let Some(scope) = self.frame_loaded_scope.borrow().as_ref() {
            let mut reserved = std::collections::HashSet::new();
            collect_direct_strings_stmt(scope, &mut reserved);
            data.as2_frame_loaded_reserved_names = reserved;
        }
        if let Some(usage) = self.get_register_usage() {
            data.as2_register_reads = usage.reads_by_address();
        }
        data.as2_shared_operand_stack = *self.shares_operand_stack.borrow();
        data.as2_reg_names
            .clone_from(&self.source.register_names.borrow());
    }
}
