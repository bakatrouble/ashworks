// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.SourceGeneratorLocalData`:
//! local data for the source generator.
//!
//! Adapter mapping (recorded per user direction — reuse in-tree
//! ABC types, never duplicate): Java `ABCException` ->
//! `ash_abc_core::structured::Exception`, Java `MethodBody` ->
//! `ash_abc_core::structured::MethodBody`, Java `ScriptInfo` ->
//! `ash_abc_core::structured::Script` (the decompiler-side ScriptInfo
//! superset — modified/deleted flags, script packs — lands with
//! the `AVM2Code` port slice; until then only the wire shape is
//! carried). Java `traitUsages` is a `HashMap<MethodBody, ...>`
//! (identity keys); the in-tree `MethodBody` is not `Hash`, so
//! insertion-ordered pairs are used with get/set helpers.

use std::collections::HashMap;

use ash_abc_core::structured::{Exception, MethodBody, Script};

use crate::flash::abc::avm2::parser::script::namespace_item::NamespaceItem;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::GraphTargetItem;

/// Local data for source generation (Java
/// `SourceGeneratorLocalData`).
#[derive(Debug)]
pub struct SourceGeneratorLocalData {
    /// Map of variable name to register number (Java
    /// `registerVars`).
    pub register_vars: HashMap<String, i32>,
    /// In function level (Java `inFunction`).
    pub in_function: Option<i32>,
    /// In method (Java `inMethod`).
    pub in_method: Option<bool>,
    /// For-in level (Java `forInLevel`).
    pub for_in_level: Option<i32>,
    /// AVM2 exceptions (Java `exceptions`).
    pub exceptions: Vec<Exception>,
    /// Finally catch ids (Java `finallyCatches`).
    pub finally_catches: Vec<i32>,
    /// Finally-opened loop ids (Java `finallyOpenedLoops`).
    pub finally_opened_loops: Vec<Vec<i64>>,
    /// Finally use counter (Java `finallyCounter`).
    pub finally_counter: crate::graph::fast_hasher::FastHashMap<i32, i32>,
    /// Register number for finally block (Java
    /// `finallyRegister`).
    pub finally_register: i32,
    /// Current class base name (Java `currentClassBaseName`).
    pub current_class_base_name: Option<String>,
    /// Super class name (Java `superClass`).
    pub super_class: Option<String>,
    /// Super package name (Java `superPkg`).
    pub super_pkg: Option<DottedChain>,
    /// Activation register number (Java `activationReg`).
    pub activation_reg: i32,
    /// Call stack (Java `callStack`).
    pub call_stack: Vec<MethodBody>,
    /// Method-body trait usages (Java `traitUsages`); see module
    /// doc for the pair-list adapter.
    pub trait_usages: Vec<(MethodBody, Vec<i32>)>,
    /// Current package (Java `pkg`, default `TOPLEVEL`).
    pub pkg: DottedChain,
    /// Scope stack (Java `scopeStack`).
    pub scope_stack: Vec<crate::graph::item_arena::ItemId>,
    /// Current script (Java `currentScript`; adapter in module
    /// doc).
    pub current_script: Option<Script>,
    /// Current script index (Java `scriptIndex`).
    pub script_index: Option<i32>,
    /// In sub method (Java `subMethod`).
    pub sub_method: bool,
    /// Current private namespace id (Java `privateNs`).
    pub private_ns: i32,
    /// Current protected namespace id (Java `protectedNs`).
    pub protected_ns: i32,
    /// Current static protected namespace id (Java
    /// `staticProtectedNs`).
    pub static_protected_ns: i32,
    /// Current internal namespace id (Java `internalNs`).
    pub internal_ns: i32,
    /// In static method (Java `isStatic`).
    pub is_static: bool,
    /// Opened loop ids (Java `openedLoops`).
    pub opened_loops: Vec<i64>,
    /// Opened loop ids for catch blocks (Java
    /// `catchesOpenedLoops`).
    pub catches_opened_loops: Vec<Vec<i64>>,
    /// Temp registers used in catch blocks (Java
    /// `catchesTempRegs`).
    pub catches_temp_regs: Vec<i32>,
    /// Document class (Java `documentClass`).
    pub document_class: Option<String>,
    /// Second run (Java `secondRun`).
    pub second_run: bool,
    /// Number context (Java `numberContext`).
    pub number_context: Option<i32>,
    /// Imported classes (Java `importedClasses`).
    pub imported_classes: Vec<DottedChain>,
    /// Opened namespaces (Java `openedNamespaces`).
    pub opened_namespaces: Vec<NamespaceItem>,
    /// Current method return type (Java `returnType`).
    pub return_type: Option<Box<dyn GraphTargetItem>>,
}

impl SourceGeneratorLocalData {
    /// Constructs new source-generator local data (Java
    /// constructor); remaining fields take Java defaults.
    #[must_use]
    pub fn new(
        register_vars: HashMap<String, i32>,
        in_function: Option<i32>,
        in_method: Option<bool>,
        for_in_level: Option<i32>,
    ) -> Self {
        Self {
            register_vars,
            in_function,
            in_method,
            for_in_level,
            exceptions: Vec::new(),
            finally_catches: Vec::new(),
            finally_opened_loops: Vec::new(),
            finally_counter: crate::graph::fast_hasher::fast_hash_map(),
            finally_register: -1,
            current_class_base_name: None,
            super_class: None,
            super_pkg: None,
            activation_reg: 0,
            call_stack: Vec::new(),
            trait_usages: Vec::new(),
            pkg: DottedChain::top_level(),
            scope_stack: Vec::new(),
            current_script: None,
            script_index: None,
            sub_method: false,
            private_ns: 0,
            protected_ns: 0,
            static_protected_ns: 0,
            internal_ns: 0,
            is_static: false,
            opened_loops: Vec::new(),
            catches_opened_loops: Vec::new(),
            catches_temp_regs: Vec::new(),
            document_class: None,
            second_run: false,
            number_context: None,
            imported_classes: Vec::new(),
            opened_namespaces: Vec::new(),
            return_type: None,
        }
    }

    /// Full class name (Java `getFullClass`): package plus base
    /// name. Java's null-`pkg` branch is unrepresentable here
    /// (`pkg` defaults to `TOPLEVEL` and is never null).
    #[must_use]
    pub fn get_full_class(&self) -> String {
        self.pkg
            .add_with_suffix(self.current_class_base_name.as_deref())
            .to_raw_string()
    }

    /// Trait usages recorded for a method body (Java
    /// `traitUsages.get`).
    #[must_use]
    pub fn get_trait_usages(&self, body: &MethodBody) -> Option<&Vec<i32>> {
        self.trait_usages
            .iter()
            .find(|(known, _)| known == body)
            .map(|(_, usages)| usages)
    }

    /// Records trait usages for a method body (Java
    /// `traitUsages.put`).
    pub fn set_trait_usages(&mut self, body: MethodBody, usages: Vec<i32>) {
        if let Some(entry) = self
            .trait_usages
            .iter_mut()
            .find(|(known, _)| *known == body)
        {
            entry.1 = usages;
        } else {
            self.trait_usages.push((body, usages));
        }
    }
}
