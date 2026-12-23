// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.model.LocalData`.
//!
//! The Java god-object is split into the immutable
//! per-decompile [`SharedContext`] (ABC, indexes, versions,
//! dialect) and the mutable per-render [`RenderState`]
//! (register names, seen methods, deobfuscation records,
//! call stack). Render entry points take both explicitly;
//! [`LocalDataParts`] bundles the pair for owners that hold
//! print context across calls (no `Deref` shim: accesses go
//! through the named fields).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::dotted_chain::DottedChain;
use crate::graph::abc_indexing::AbcIndexing;
use crate::graph::action_model::as2_class_member_scope::As2ClassMemberScope;
use crate::graph::avm2_constant_pool::Avm2ConstantPool;
use crate::graph::trait_convert_hooks::TraitConvertHooks;

/// Print dialect (replaces the `has_avm2_constants` flag:
/// Java `constantsAvm2 != null`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocalDialect {
    /// AS2 printing (no AVM2 constant pool).
    #[default]
    As2,
    /// AS3/AVM2 printing (constant pool present).
    Avm2,
}

/// Immutable per-decompile print context (Java `LocalData`
/// fields that never mutate during a render).
#[derive(Debug, Clone)]
pub struct SharedContext {
    /// SWF version (Java `swfVersion`).
    pub swf_version: i32,
    /// Class index (Java `classIndex`).
    pub class_index: i32,
    /// Script index, -1 when none (Java `scriptIndex`).
    pub script_index: i32,
    /// Wrapped ABC (Java `abc`, in-tree `ash_abc_core::structured::Abc`).
    pub abc: Option<Rc<Abc>>,
    /// ABC indexing (Java `abcIndex`); `None` = Java `null`.
    pub abc_index: Option<Rc<AbcIndexing>>,
    /// AVM2 constant pool adapter (Java `constantsAvm2`).
    pub constants_avm2: Option<Rc<Avm2ConstantPool>>,
    /// AS2 class member scope (Java `as2ClassMemberScope`,
    /// default null; set by the AS2 class conversion).
    pub as2_class_member_scope: Option<As2ClassMemberScope>,
    /// Heuristic local naming (port extension; carried for
    /// nested-function renders). Default false.
    pub heuristic_local_names: bool,
    /// Deobfuscation mode (port extension mirroring
    /// `ConvertData.deobfuscationMode`). Default 0.
    pub deobfuscation_mode: i32,
    /// Generated namespace aliases by URI (Java writer's
    /// generated namespaces; `None` mirrors the Java null map,
    /// i.e. generation disabled). Shared behind `Rc` so
    /// nested renders clone the context cheaply.
    pub generated_namespaces: Option<Rc<HashMap<String, DottedChain>>>,
    /// Print dialect (Java `constantsAvm2 != null`).
    pub dialect: LocalDialect,
    /// Dialect-side trait-conversion hooks (installed by
    /// the flash driver; copied into nested
    /// `ConvertData`s at render boundaries).
    pub trait_convert_hooks: Option<Rc<dyn TraitConvertHooks>>,
}

/// Mutable per-render print state (Java `LocalData` fields
/// that renders update as they go).
#[derive(Debug, Clone, Default)]
pub struct RenderState {
    /// Used deobfuscations (Java `usedDeobfuscations`).
    pub used_deobfuscations: HashSet<String>,
    /// Fully qualified names (Java `fullyQualifiedNames`).
    pub fully_qualified_names: Vec<DottedChain>,
    /// Local register names by index (Java `localRegNames`).
    pub local_reg_names: HashMap<i32, String>,
    /// Seen method ids (Java `seenMethods`).
    pub seen_methods: HashSet<i32>,
    /// Method body call stack (Java `callStack`).
    pub call_stack: Vec<Rc<MethodBody>>,
}

/// Bundle of the shared context and the render state for
/// owners that hold print context across calls. Access goes
/// through the named fields (`parts.shared.abc`,
/// `parts.state.local_reg_names`); there is no `Deref` shim.
#[derive(Debug, Clone)]
pub struct LocalDataParts {
    /// Immutable per-decompile context.
    pub shared: SharedContext,
    /// Mutable per-render state.
    pub state: RenderState,
}

/// Arguments for [`LocalDataParts::create`].
/// Read-only inputs of [`create`].
pub struct CreateInputs<'a> {
    pub call_stack: Vec<Rc<MethodBody>>,
    pub abc: &'a Rc<Abc>,
    pub local_reg_names: HashMap<i32, String>,
    pub fully_qualified_names: Vec<DottedChain>,
    pub seen_methods: HashSet<i32>,
    pub swf_version: i32,
    pub used_deobfuscations: HashSet<String>,
    pub class_index: i32,
}

impl SharedContext {
    /// Context with Java defaults (AS2 dialect, no ABC).
    #[must_use]
    pub fn new() -> Self {
        Self {
            swf_version: 0,
            class_index: 0,
            script_index: -1,
            abc: None,
            abc_index: None,
            constants_avm2: None,
            as2_class_member_scope: None,
            heuristic_local_names: false,
            deobfuscation_mode: 0,
            generated_namespaces: None,
            dialect: LocalDialect::As2,
            trait_convert_hooks: None,
        }
    }

    /// Java `LocalData.empty` equivalent (fresh instance).
    #[must_use]
    pub fn empty() -> Self {
        Self::new()
    }

    /// Generated namespace alias for a URI, if any (Java
    /// `getGeneratedNamespace(String)`).
    #[must_use]
    pub fn generated_namespace(&self, uri: &str) -> Option<&DottedChain> {
        self.generated_namespaces
            .as_ref()
            .and_then(|namespaces| namespaces.get(uri))
    }

    /// Whether printing as AS3 (Java `as3` derivation in items:
    /// `localData.constantsAvm2 != null`).
    #[must_use]
    pub fn is_as3(&self) -> bool {
        self.dialect == LocalDialect::Avm2 || self.constants_avm2.is_some()
    }
}

impl Default for SharedContext {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderState {
    /// Empty render state (Java `LocalData` defaults for the
    /// mutable fields).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl LocalDataParts {
    /// Bundle with Java defaults (fresh, AS2).
    #[must_use]
    pub fn new() -> Self {
        Self {
            shared: SharedContext::new(),
            state: RenderState::new(),
        }
    }

    /// Default bundle (Java `LocalData.empty` equivalent).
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
    /// `abcIndex` parameter is not taken here (set the
    /// `abc_index` field on the shared context), and
    /// there are no `exportMode` or `swf` fields; the ABC
    /// constant pool is wrapped in `constants_avm2`.
    #[must_use]
    pub fn create(script_index: i32, inputs: &CreateInputs<'_>) -> Self {
        let call_stack = inputs.call_stack.clone();
        let abc = inputs.abc;
        let local_reg_names = inputs.local_reg_names.clone();
        let fully_qualified_names = inputs.fully_qualified_names.clone();
        let seen_methods = inputs.seen_methods.clone();
        let swf_version = inputs.swf_version;
        let used_deobfuscations = inputs.used_deobfuscations.clone();
        let class_index = inputs.class_index;

        Self {
            shared: SharedContext {
                swf_version,
                class_index,
                script_index,
                abc: Some(abc.clone()),
                abc_index: None,
                constants_avm2: Some(Rc::new(Avm2ConstantPool::new(abc.clone()))),
                as2_class_member_scope: None,
                heuristic_local_names: false,
                deobfuscation_mode: 0,
                generated_namespaces: None,
                dialect: LocalDialect::Avm2,
                trait_convert_hooks: None,
            },
            state: RenderState {
                used_deobfuscations,
                fully_qualified_names,
                local_reg_names,
                seen_methods,
                call_stack,
            },
        }
    }
}

impl Default for LocalDataParts {
    fn default() -> Self {
        Self::new()
    }
}
