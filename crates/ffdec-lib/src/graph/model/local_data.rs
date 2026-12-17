// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.model.LocalData`.
//!
//! Java fields referencing not-yet-ported types (`SWF`, `ABC`,
//! `AVM2ConstantPool`, `AbcIndexing`, `MethodBody`,
//! `ConstantPool`, `As2ClassMemberScope`, `ScriptExportMode`) are
//! represented by the documented stand-ins below until their own
//! port slices land; every field is named here so the mapping is
//! complete. `create(...)` factory overloads land with those
//! types. See the file map (PARTIAL).

use std::collections::{HashMap, HashSet};

use crate::graph::dotted_chain::DottedChain;

/// Local data for printing/translation (Java `LocalData`).
#[derive(Debug, Clone)]
pub struct LocalData {
    /// Used deobfuscations (Java `usedDeobfuscations`).
    pub used_deobfuscations: HashSet<String>,
    /// Fully qualified names (Java `fullyQualifiedNames`).
    pub fully_qualified_names: Vec<DottedChain>,
    /// Local register names by index (Java `localRegNames`).
    pub local_reg_names: HashMap<i32, String>,
    /// SWF version (Java `swfVersion`).
    pub swf_version: i32,
    /// Class index (Java `classIndex`).
    pub class_index: i32,
    /// Script index, -1 when none (Java `scriptIndex`).
    pub script_index: i32,
    /// Seen method ids (Java `seenMethods`).
    pub seen_methods: HashSet<i32>,
    /// Stand-in for Java `constantsAvm2 != null` (printed code
    /// branches on `as3 = localData.constantsAvm2 != null`):
    /// whether an AVM2 constant pool is present. Replaced by the
    /// real pool field when `AVM2ConstantPool` is ported.
    pub has_avm2_constants: bool,
}

impl Default for LocalData {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalData {
    /// Constructs local data with Java defaults (Java `empty`
    /// singleton shape; Rust returns a fresh value per call instead
    /// of a shared mutable singleton).
    #[must_use]
    pub fn new() -> Self {
        Self {
            used_deobfuscations: HashSet::new(),
            fully_qualified_names: Vec::new(),
            local_reg_names: HashMap::new(),
            swf_version: 0,
            class_index: 0,
            script_index: -1,
            seen_methods: HashSet::new(),
            has_avm2_constants: false,
        }
    }

    /// Java `LocalData.empty` equivalent (fresh instance).
    #[must_use]
    pub fn empty() -> Self {
        Self::new()
    }

    /// Whether printing as AS3 (Java `as3` derivation in items:
    /// `localData.constantsAvm2 != null`).
    #[must_use]
    pub fn is_as3(&self) -> bool {
        self.has_avm2_constants
    }
}
