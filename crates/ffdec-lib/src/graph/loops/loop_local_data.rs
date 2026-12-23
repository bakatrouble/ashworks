// SPDX-License-Identifier: LGPL-3.0-or-later
//! `LoopLocalData` of `Graph` (split of `Graph.java`): the
//! saved per-loop state threaded through `printGraph`'s loop
//! stack into `handleLoop`.
//!
//! Java holds live references (the loop item, its command
//! list, the pre-loop stack); the step-7 flip carries the
//! same aliasing through shared `StmtList` cells and owned
//! statement clones (`Stmt` clones share expression `Rc`s).

use crate::graph::graph_part::GraphPartRef;
use crate::graph::ir::Stmt;
use crate::graph::ir::print_arena::StmtList;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

/// Saved loop state (Java inner class `LoopLocalData`).
#[derive(Debug)]
pub struct LoopLocalData {
    /// Universal loop statement being built (Java
    /// `loopItem`).
    pub loop_item: Option<Stmt>,
    /// The loop item's command list cell (Java
    /// `loopItem.commands`, aliased with the printGraph
    /// `currentRet` of the loop body; carried explicitly —
    /// documented adaptation).
    pub commands: StmtList,
    /// Whether currently in a loop (Java `isLoop`).
    pub is_loop: bool,
    /// Current loop statement (Java `li`).
    pub li: Option<Stmt>,
    /// Current loop (Java `currentLoop`).
    pub current_loop: Option<LoopRef>,
    /// Loop type already decided (Java `loopTypeFound`).
    pub loop_type_found: bool,
    /// Do-while shape candidate (Java `doWhileCandidate`).
    pub do_while_candidate: bool,
    /// Precontinue commands (Java `precontinueCommands`).
    pub precontinue_commands: StmtList,
    /// Part being processed (Java `part`).
    pub part: Option<GraphPartRef>,
    /// Stop parts (Java `stopPart`).
    pub stop_part: Vec<GraphPartRef>,
    /// Stop part kinds (Java `stopPartKind`).
    pub stop_part_kind: Vec<StopPartKind>,
    /// Return list being built (Java `ret`).
    pub ret: StmtList,
    /// Stack before the loop (Java `sPreLoop`).
    pub s_pre_loop: Option<TranslateStack>,
}

/// Read-only inputs of [`new`].
pub struct LoopLocalDataInputs {
    pub part: Option<GraphPartRef>,
    pub is_loop: bool,
    pub loop_item: Option<Stmt>,
    pub commands: StmtList,
    pub li: Option<Stmt>,
    pub current_loop: Option<LoopRef>,
    pub loop_type_found: bool,
    pub do_while_candidate: bool,
}

impl LoopLocalData {
    /// Constructs the saved state (Java constructor).
    #[must_use]
    pub fn new(
        precontinue_commands: StmtList,
        stop_part: Vec<GraphPartRef>,
        stop_part_kind: Vec<StopPartKind>,
        ret: StmtList,
        s_pre_loop: Option<TranslateStack>,
        inputs: &LoopLocalDataInputs,
    ) -> Self {
        let part = inputs.part.clone();
        let is_loop = inputs.is_loop;
        let loop_item = inputs.loop_item.clone();
        let commands = inputs.commands.clone();
        let li = inputs.li.clone();
        let current_loop = inputs.current_loop.clone();
        let loop_type_found = inputs.loop_type_found;
        let do_while_candidate = inputs.do_while_candidate;

        Self {
            loop_item,
            commands,
            is_loop,
            li,
            current_loop,
            loop_type_found,
            do_while_candidate,
            precontinue_commands,
            part,
            stop_part,
            stop_part_kind,
            ret,
            s_pre_loop,
        }
    }
}
