// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.model.LocalData`.
//!
//! Java fields referencing not-yet-ported types (`SWF`,
//! `ConstantPool`, `As2ClassMemberScope`,
//! `ScriptExportMode`) are represented by the documented
//! stand-ins below until their own port slices land; every
//! field is named here so the mapping is complete.
//! `create(...)` factory overloads land with those types.
//! ABC-bound fields (`abc`, `abcIndex`, `constantsAvm2`,
//! `callStack`) hold real in-tree types via the adapter in
//! `flash::abc::avm2::avm2_constant_pool` and the
//! `AbcIndexing` port. See the file map (PARTIAL).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::action::model::as2_class_member_scope::As2ClassMemberScope;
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
    /// whether an AVM2 constant pool is present. New code
    /// sets `constants_avm2`; `is_as3` checks either.
    pub has_avm2_constants: bool,
    /// Wrapped ABC (Java `abc`, in-tree `ash_abc_core::structured::Abc`).
    pub abc: Option<Rc<Abc>>,
    /// ABC indexing (Java `abcIndex`); `None` = Java
    /// `null` (callers that hold an index set the field
    /// after `create`, whose upstream parameter the port
    /// factory drops — see `create`).
    pub abc_index: Option<Rc<AbcIndexing>>,
    /// AVM2 constant pool adapter (Java `constantsAvm2`).
    pub constants_avm2: Option<Rc<Avm2ConstantPool>>,
    /// Method body call stack (Java `callStack`).
    pub call_stack: Vec<Rc<MethodBody>>,
    /// Heuristic local naming (port
    /// extension; carried for nested-function
    /// renders, which re-derive names for their
    /// own body). Default false.
    pub heuristic_local_names: bool,
    /// Deobfuscation mode (port
    /// extension mirroring `ConvertData.
    /// deobfuscationMode`; carried for
    /// nested-function renders, which
    /// re-convert their own body). Default 0.
    pub deobfuscation_mode: i32,
    /// AS2 class member scope (Java `as2ClassMemberScope`,
    /// default null; set by the AS2 class conversion).
    pub as2_class_member_scope: Option<As2ClassMemberScope>,
    /// Generated namespace aliases by URI (Java
    /// the Java writer's generated namespaces, carried here as
    /// print context; `None` mirrors the Java null map, i.e.
    /// generation disabled).
    pub generated_namespaces: Option<HashMap<String, DottedChain>>,
}

impl Default for LocalData {
    fn default() -> Self {
        Self::new()
    }
}

/// Arguments for [`create`].
pub struct CreateArgs<'a1> {
    pub call_stack: Vec<Rc<MethodBody>>,
    pub abc: &'a1 Rc<Abc>,
    pub local_reg_names: HashMap<i32, String>,
    pub fully_qualified_names: Vec<DottedChain>,
    pub seen_methods: HashSet<i32>,
    pub swf_version: i32,
    pub used_deobfuscations: HashSet<String>,
    pub class_index: i32,
    pub script_index: i32,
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
            abc: None,
            abc_index: None,
            constants_avm2: None,
            heuristic_local_names: false,
            deobfuscation_mode: 0,
            call_stack: Vec::new(),
            as2_class_member_scope: None,
            generated_namespaces: None,
        }
    }

    /// Generated namespace alias for a URI, if any (Java
    /// `getGeneratedNamespace(String)` (Java writer)).
    #[must_use]
    pub fn generated_namespace(&self, uri: &str) -> Option<&DottedChain> {
        self.generated_namespaces
            .as_ref()
            .and_then(|namespaces| namespaces.get(uri))
    }

    /// Java `LocalData.empty` equivalent (fresh instance).
    #[must_use]
    pub fn empty() -> Self {
        Self::new()
    }

    /// Conversion local data (Java
    /// `LocalData.create(callStack, abcIndex, abc,
    /// localRegNames, fullyQualifiedNames,
    /// seenMethods, exportMode, swfVersion,
    /// usedDeobfuscations, classIndex,
    /// scriptIndex)`). Documented drops: the
    /// `abcIndex` parameter is not taken here
    /// (set the `abc_index` field on the result),
    /// and there are no `exportMode` or `swf`
    /// fields; the ABC constant pool is wrapped
    /// in `constants_avm2`.
    #[must_use]
    pub fn create(args: CreateArgs<'_>) -> Self {
        let CreateArgs {
            call_stack,
            abc,
            local_reg_names,
            fully_qualified_names,
            seen_methods,
            swf_version,
            used_deobfuscations,
            class_index,
            script_index,
        } = args;
        Self {
            used_deobfuscations,
            fully_qualified_names,
            local_reg_names,
            swf_version,
            class_index,
            script_index,
            seen_methods,
            has_avm2_constants: true,
            abc: Some(abc.clone()),
            abc_index: None,
            constants_avm2: Some(Rc::new(Avm2ConstantPool::new(abc.clone()))),
            heuristic_local_names: false,
            deobfuscation_mode: 0,
            call_stack,
            as2_class_member_scope: None,
            generated_namespaces: None,
        }
    }

    /// Whether printing as AS3 (Java `as3` derivation in items:
    /// `localData.constantsAvm2 != null`).
    #[must_use]
    pub fn is_as3(&self) -> bool {
        self.constants_avm2.is_some() || self.has_avm2_constants
    }
}
