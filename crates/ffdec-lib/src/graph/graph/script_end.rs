// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trailing script-end stripping of `Graph`
//! (split of `Graph.java`): `processScriptEnd`.
//!
//! Step-7 flip: runs on the IR tree `printGraph`
//! produced directly (statement-nested like the legacy
//! item tree, so the legacy tail reach is replicated
//! exactly — the step-6b post-conversion reach problem
//! no longer applies).

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::is_block_stmt;
use crate::ir::Stmt;

impl GraphContext {
    /// Removes trailing script ends (Java
    /// `processScriptEnd`).
    pub fn process_script_end(ret: &mut Vec<Stmt>) {
        if ret
            .last()
            .is_some_and(|last| matches!(last, Stmt::ScriptEnd(_)))
        {
            ret.pop();
            Self::process_script_end(ret);
            return;
        }
        let Some(last) = ret.last() else {
            return;
        };
        if !is_block_stmt(last) {
            return;
        }
        if matches!(
            last,
            Stmt::Switch { .. }
                | Stmt::While { .. }
                | Stmt::DoWhile { .. }
                | Stmt::For { .. }
                | Stmt::ForIn { .. }
                | Stmt::UniversalLoop { .. }
                | Stmt::As2ForIn { .. }
        ) {
            return;
        }
        if let Some(last_mut) = ret.last_mut() {
            for sub in last_mut.subs_mut() {
                Self::process_script_end(sub);
            }
        }
    }
}
