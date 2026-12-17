// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared context/state of `printGraph` (split of
//! `Graph.java`): `PrintCx` (Java parameters) and
//! `PrintState` (Java loop locals threaded through branch
//! helpers).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::cmd_list::{CmdList, cmd_list_new};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::helpers::reference::Reference;

/// Shared print-graph context (Java `printGraph` parameters).
pub struct PrintCx<'a> {
    /// Has-empty-stack-pops flag (Java `hasEmptyStackPops`).
    pub has_empty_stack_pops: &'a Reference<bool>,
    /// Found gotos (Java `foundGotos`).
    pub found_gotos: &'a mut Vec<GotoItem>,
    /// Part codes (Java `partCodes`).
    pub part_codes: &'a mut Vec<(GraphPartRef, CmdList)>,
    /// Part code positions (Java `partCodePos`).
    pub part_code_pos: &'a mut Vec<(GraphPartRef, i32)>,
    /// Visited parts (Java `visited`).
    pub visited: &'a mut Vec<GraphPartRef>,
    /// Local data cell (Java `localData`).
    pub local_data: &'a Rc<RefCell<dyn BaseLocalData>>,
    /// All parts (Java `allParts`).
    pub all_parts: &'a [GraphPartRef],
    /// Loops (Java `loops`).
    pub loops: &'a mut Vec<LoopRef>,
    /// Throw states (Java `throwStates`).
    pub throw_states: &'a mut [ThrowState],
    /// Static operation (unused, Java `staticOperation`).
    pub static_operation: i32,
    /// Debug path (Java `path`).
    pub path: Option<&'a str>,
}

/// Mutable per-walk loop state (Java `printGraph` locals).
#[derive(Default)]
pub struct PrintState {
    /// Whether the current part starts a loop (Java `isLoop`).
    pub is_loop: bool,
    /// Current loop (Java `currentLoop`).
    pub current_loop: Option<LoopRef>,
    /// Universal loop item being built (Java `loopItem`).
    pub loop_item: Option<Box<dyn GraphTargetItem>>,
    /// Current loop item (Java `li`).
    pub li: Option<Box<dyn GraphTargetItem>>,
    /// Loop type decided (Java `loopTypeFound`).
    pub loop_type_found: bool,
    /// Do-while candidate (Java `doWhileCandidate`).
    pub do_while_candidate: bool,
    /// Precontinue commands (Java `precontinueCommands`).
    pub precontinue_commands: CmdList,
    /// Stack before the loop (Java `sPreLoop`).
    pub s_pre_loop: Option<TranslateStack>,
    /// Next part to continue at (Java `nextOnePart`).
    pub next_one_part: Option<GraphPartRef>,
}

impl PrintState {
    pub(crate) fn new() -> Self {
        Self {
            precontinue_commands: cmd_list_new(),
            ..Self::default()
        }
    }

    pub(crate) fn reset_for_next_part(&mut self) {
        self.is_loop = false;
        self.li = None;
        self.current_loop = None;
        self.loop_type_found = false;
        self.do_while_candidate = false;
        self.precontinue_commands = cmd_list_new();
        self.s_pre_loop = None;
    }
}

/// Java `Helper.formatAddress` default (hex, `%04x`;
/// `decimalAddress` config defaults false and no
/// `Configuration` port exists yet — documented assumption).
#[must_use]
pub fn format_address(address: i64) -> String {
    format!("{address:04x}")
}
