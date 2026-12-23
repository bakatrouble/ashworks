// SPDX-License-Identifier: LGPL-3.0-or-later
//! Naming pass context (§2A): resolves local
//! register names once per body from `LocalData`, owning
//! the used-deobfuscations set here so printing never
//! re-derives names, clones sets, or mutates the writer.
//!
//! Per-register resolution mirrors
//! `AVM2Item.localRegName` exactly: the used set is cloned
//! from the initial `LocalData.used_deobfuscations` for
//! every register (the old code cloned per call), so the
//! result for a register depends only on that initial set.

use std::collections::{HashMap, HashSet};

use crate::flash::identifiers_deobfuscation::print::print_identifier;
use crate::graph::model::local_data::{RenderState, SharedContext};

use super::Dialect;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::graph::dotted_chain::DottedChain;

/// Print-time naming context (immutable during printing).
#[derive(Debug, Clone)]
pub struct PrintCtx {
    /// Resolved register names by index.
    pub reg_names: HashMap<i32, String>,
    /// Whether an AVM2 constant pool is present
    /// (Java `localData.constantsAvm2 != null` gate for
    /// implicit-coerce insertion).
    pub has_abc: bool,
    /// Body dialect.
    pub dialect: Dialect,
    /// Temp indices marked as declarations by the final
    /// handle pass (set-temps in expression
    /// position print the declaration form for these).
    pub temp_declarations: HashSet<i32>,
    /// Wrapped ABC (trait-declaration statement printing).
    pub abc: Option<std::rc::Rc<ash_abc_core::structured::Abc>>,
    /// ABC indexing (trait-declaration statement printing).
    pub abc_index: Option<std::rc::Rc<AbcIndexing>>,
    /// Fully qualified names.
    pub fully_qualified_names: Vec<DottedChain>,
    /// SWF version.
    pub swf_version: i32,
}

impl PrintCtx {
    /// Empty context (Java `LocalData.empty` shape).
    #[must_use]
    pub fn empty() -> Self {
        Self {
            reg_names: HashMap::new(),
            has_abc: false,
            dialect: Dialect::As3,
            temp_declarations: HashSet::new(),
            abc: None,
            abc_index: None,
            fully_qualified_names: Vec::new(),
            swf_version: 0,
        }
    }

    /// Builds the context from `LocalData` (the naming pass).
    #[must_use]
    pub fn from_local_data(shared: &SharedContext, state: &RenderState, dialect: Dialect) -> Self {
        let mut used_base: HashSet<String> = state.used_deobfuscations.clone();
        let mut reg_names = HashMap::with_capacity(state.local_reg_names.len());
        for (reg, name) in &state.local_reg_names {
            let mut used = used_base.clone();
            let resolved = print_identifier(None, &mut used, true, name, &[]);
            reg_names.insert(*reg, resolved);
        }
        used_base.clear();
        Self {
            reg_names,
            has_abc: shared.abc.is_some(),
            dialect,
            temp_declarations: HashSet::new(),
            abc: shared.abc.clone(),
            abc_index: shared.abc_index.clone(),
            fully_qualified_names: state.fully_qualified_names.clone(),
            swf_version: shared.swf_version,
        }
    }

    /// Local register name (Java `localRegName` tail rules:
    /// register 0 is `this`, others `_loc<reg>_`).
    #[must_use]
    pub fn reg_name(&self, reg: i32) -> String {
        if let Some(name) = self.reg_names.get(&reg) {
            return name.clone();
        }
        if reg == 0 {
            return "this".to_string();
        }
        format!("_loc{reg}_")
    }
}
