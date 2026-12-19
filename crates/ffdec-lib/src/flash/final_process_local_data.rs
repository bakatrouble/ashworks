// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.FinalProcessLocalData`:
//! final decompilation processing local data.

use std::collections::{HashMap, HashSet};

use crate::graph::loop_::LoopRef;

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
    pub register_usage:
        crate::graph::fast_hasher::FastHashMap<i32, crate::graph::fast_hasher::FastHashSet<i32>>,
    /// AVM2 bottom-stack set locals by source-address key
    /// (Java `AVM2FinalProcessLocalData.bottomSetLocals`; the
    /// port holds the base data as one struct, so AVM2 fields
    /// ride along as extension fields, cf. `LocalData`).
    pub avm2_bottom_set_locals: Vec<usize>,
    /// AVM2 local register names (Java
    /// `AVM2FinalProcessLocalData.localRegNames`).
    pub avm2_local_reg_names: HashMap<i32, String>,
    /// `doNotProcessIfs` at capture time (FLEX-282 D3:
    /// first-pass bodies skip final processing entirely).
    pub do_not_process_ifs: bool,
}

impl FinalProcessLocalData {
    /// Constructs new final process local data (Java constructor).
    #[must_use]
    pub fn new(loops: Vec<LoopRef>) -> Self {
        Self {
            temporary_registers: HashSet::new(),
            loops,
            register_usage: crate::graph::fast_hasher::fast_hash_map(),
            avm2_bottom_set_locals: Vec::new(),
            avm2_local_reg_names: HashMap::new(),
            do_not_process_ifs: false,
        }
    }

    /// Register usage for a given setLocal ip (Java
    /// `getRegisterUsage`); empty when untracked. Java returns the
    /// live set; here a clone is returned (documented deviation —
    /// callers that accumulate write through `register_usage`).
    #[must_use]
    pub fn get_register_usage(
        &self,
        set_local_ip: i32,
    ) -> crate::graph::fast_hasher::FastHashSet<i32> {
        self.register_usage
            .get(&set_local_ip)
            .cloned()
            .unwrap_or_default()
    }
}
