// SPDX-License-Identifier: LGPL-3.0-or-later
//! `LoopLocalData` of `Graph` (split of `Graph.java`): the
//! saved per-loop state threaded through `printGraph`'s loop
//! stack into `handleLoop` (port in the printGraph slice).
//!
//! Java holds live references (the loop item, its command
//! list, the pre-loop stack); Rust holds owned clones
//! (`clone_box` for items, `TranslateStack::clone`, shared
//! `CmdList` cells for lists).

use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

/// Saved loop state (Java inner class `LoopLocalData`).
#[derive(Debug)]
pub struct LoopLocalData {
    /// Universal loop item being built (Java `loopItem`).
    pub loop_item: Option<Box<dyn GraphTargetItem>>,
    /// The loop item's command list cell (Java
    /// `loopItem.commands`, aliased with the printGraph
    /// `currentRet` of the loop body; Rust carries the cell
    /// explicitly — documented adaptation).
    pub commands: CmdList,
    /// Whether currently in a loop (Java `isLoop`).
    pub is_loop: bool,
    /// Current loop item (Java `li`).
    pub li: Option<Box<dyn GraphTargetItem>>,
    /// Current loop (Java `currentLoop`).
    pub current_loop: Option<LoopRef>,
    /// Loop type already decided (Java `loopTypeFound`).
    pub loop_type_found: bool,
    /// Do-while shape candidate (Java `doWhileCandidate`).
    pub do_while_candidate: bool,
    /// Precontinue commands (Java `precontinueCommands`).
    pub precontinue_commands: CmdList,
    /// Part being processed (Java `part`).
    pub part: Option<GraphPartRef>,
    /// Stop parts (Java `stopPart`).
    pub stop_part: Vec<GraphPartRef>,
    /// Stop part kinds (Java `stopPartKind`).
    pub stop_part_kind: Vec<StopPartKind>,
    /// Return list being built (Java `ret`).
    pub ret: CmdList,
    /// Stack before the loop (Java `sPreLoop`).
    pub s_pre_loop: Option<TranslateStack>,
}

impl LoopLocalData {
    /// Constructs the saved state (Java constructor).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the 12-argument Java LoopLocalData constructor"
    )]
    pub fn new(
        part: Option<GraphPartRef>,
        is_loop: bool,
        loop_item: Option<Box<dyn GraphTargetItem>>,
        commands: CmdList,
        li: Option<Box<dyn GraphTargetItem>>,
        current_loop: Option<LoopRef>,
        loop_type_found: bool,
        do_while_candidate: bool,
        precontinue_commands: CmdList,
        stop_part: Vec<GraphPartRef>,
        stop_part_kind: Vec<StopPartKind>,
        ret: CmdList,
        s_pre_loop: Option<TranslateStack>,
    ) -> Self {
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
