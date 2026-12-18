// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.AVM2FinalProcessLocalData`.
//!
//! Java extends `FinalProcessLocalData`; the port composes
//! it. `bottomSetLocals` is Java's identity set of
//! `SetLocalAVM2Item`s — held as allocation addresses until
//! the model slice lands the concrete item type.

use std::collections::HashMap;

use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::loop_::LoopRef;

/// AVM2 final process local data (Java
/// `AVM2FinalProcessLocalData`).
#[derive(Debug)]
pub struct Avm2FinalProcessLocalData {
    /// Base final-process data (Java superclass fields).
    pub base: FinalProcessLocalData,
    /// Local register names (Java `localRegNames`).
    pub local_reg_names: HashMap<i32, String>,
    /// Set-local position to get-local positions (Java
    /// `setLocalPosToGetLocalPos`).
    pub set_local_pos_to_get_local_pos:
        crate::graph::fast_hasher::FastHashMap<i32, crate::graph::fast_hasher::FastHashSet<i32>>,
    /// Bottom set locals (Java `bottomSetLocals`, identity
    /// set of `SetLocalAVM2Item` — held as item allocation
    /// addresses, insertion ordered).
    pub bottom_set_locals: Vec<usize>,
}

impl Avm2FinalProcessLocalData {
    /// Constructs from parts (Java constructor).
    #[must_use]
    pub fn new(
        loops: Vec<LoopRef>,
        local_reg_names: HashMap<i32, String>,
        set_local_pos_to_get_local_pos: crate::graph::fast_hasher::FastHashMap<
            i32,
            crate::graph::fast_hasher::FastHashSet<i32>,
        >,
        bottom_set_locals: Vec<usize>,
    ) -> Self {
        Self {
            base: FinalProcessLocalData::new(loops),
            local_reg_names,
            set_local_pos_to_get_local_pos,
            bottom_set_locals,
        }
    }

    /// Get-local positions for a set-local position (Java
    /// `getSetLocalUsages`; empty when absent).
    #[must_use]
    pub fn get_set_local_usages(
        &self,
        set_local_pos: i32,
    ) -> crate::graph::fast_hasher::FastHashSet<i32> {
        self.set_local_pos_to_get_local_pos
            .get(&set_local_pos)
            .cloned()
            .unwrap_or_default()
    }
}
