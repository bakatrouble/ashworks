// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.FinalProcessLocalData`:
//! final decompilation processing local data.

use std::collections::{HashMap, HashSet};

use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::FastHashSet;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::ir::ExprRef;
use crate::graph::loop_::LoopRef;
use crate::graph::translate_stack::StackSnapshot;

/// Final decompilation processing local data (Java
/// `FinalProcessLocalData`).
#[derive(Debug, Clone)]
pub struct FinalProcessLocalData {
    /// Temporary registers used in the code (Java
    /// `temporaryRegisters`).
    pub temporary_registers: HashSet<i32>,
    /// Loops in the code (Java `loops`).
    pub loops: Vec<LoopRef>,
    /// Register usage: map of setLocal ip to set of getLocal ips
    /// (Java `registerUsage`).
    pub register_usage: FastHashMap<i32, FastHashSet<i32>>,
    /// AVM2 bottom-stack set locals by source-address key
    /// (Java `AVM2FinalProcessLocalData.bottomSetLocals`; the
    /// port holds the base data as one struct, so AVM2 fields
    /// ride along as extension fields, cf. `LocalData`).
    pub avm2_bottom_set_locals: Vec<usize>,
    /// AVM2 local register names (Java
    /// `AVM2FinalProcessLocalData.localRegNames`).
    pub avm2_local_reg_names: HashMap<i32, String>,
    /// `doNotProcessIfs` at capture time (D3:
    /// first-pass bodies skip final processing entirely).
    pub do_not_process_ifs: bool,
    /// AS2 max temp index at capture (Java
    /// `ActionGraph.maxTempIndex` mirror; frame-loaded
    /// flag allocation counter seed).
    pub as2_max_temp_index: i32,
    /// AS2 frame-loaded reserved flag names (Java
    /// `frameLoadedReservedNames` initial scope set;
    /// filled at capture from the recorded scope).
    pub as2_frame_loaded_reserved_names: HashSet<String>,
    /// AS2 register reads by store address:
    /// `(store address, [(read address, read pos)])`
    /// (Java `ActionRegisterUsage.reads`; copied-key
    /// matching at the IR boundary).
    pub as2_register_reads: Vec<(i64, Vec<(i64, i32)>)>,
    /// AS2 shared-operand-stack flag at capture
    /// (Java `sharesOperandStack`; unpopped-push
    /// promotion gate).
    pub as2_shared_operand_stack: bool,
    /// AS2 register names at capture
    /// (`number -> name`; define-registers-up seed).
    pub as2_reg_names: HashMap<i32, String>,
    /// Translate-stack snapshot at capture (the
    /// `makeAllCommands` = `stack.finishBlock` inputs;
    /// drained on the IR
    /// at the conversion boundary).
    pub stack_snapshot: Option<StackSnapshot>,
    /// Print-phase goto labels in discovery order
    /// (Java `gotos` records; the boundary runs
    /// `processIfGotos` merges over them, then
    /// counts single-use labels, steps 6b/6c).
    pub goto_labels: Vec<Option<String>>,
    /// Conversion harvest at capture (step-7 flip:
    /// dup reads served during print-time conversions;
    /// boundary unread-temp sweep accounting).
    pub conversion_dup_reads: Vec<(i32, ExprRef)>,
    /// Source addresses by converted-expr `Rc` pointer
    /// harvested during print (final-process
    /// register-usage keys).
    pub conversion_expr_addrs: HashMap<usize, i32>,
    /// Source positions by converted-expr `Rc` pointer
    /// (AS2 key items; copied-enumeration matching).
    pub conversion_expr_positions: HashMap<usize, i32>,
}

impl FinalProcessLocalData {
    /// Constructs new final process local data (Java constructor).
    #[must_use]
    pub fn new(loops: Vec<LoopRef>) -> Self {
        Self {
            temporary_registers: HashSet::new(),
            loops,
            register_usage: fast_hash_map(),
            avm2_bottom_set_locals: Vec::new(),
            avm2_local_reg_names: HashMap::new(),
            do_not_process_ifs: false,
            as2_max_temp_index: 0,
            as2_frame_loaded_reserved_names: HashSet::new(),
            as2_register_reads: Vec::new(),
            as2_shared_operand_stack: false,
            as2_reg_names: HashMap::new(),
            stack_snapshot: None,
            goto_labels: Vec::new(),
            conversion_dup_reads: Vec::new(),
            conversion_expr_addrs: HashMap::new(),
            conversion_expr_positions: HashMap::new(),
        }
    }

    /// Register usage for a given setLocal ip (Java
    /// `getRegisterUsage`); empty when untracked. Java returns the
    /// live set; here a clone is returned (documented deviation —
    /// callers that accumulate write through `register_usage`).
    #[must_use]
    pub fn get_register_usage(&self, set_local_ip: i32) -> FastHashSet<i32> {
        self.register_usage
            .get(&set_local_ip)
            .cloned()
            .unwrap_or_default()
    }
}
