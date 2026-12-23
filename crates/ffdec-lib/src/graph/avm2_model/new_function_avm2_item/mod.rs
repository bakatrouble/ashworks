// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NewFunctionAVM2Item`.
//!
//! `appendTo` body printing landed in 6e-98 over the
//! landed `MethodBody` convert/write stack (the same
//! one the script-pack renderer uses) and the
//! `MethodInfo` header helpers. Documented deviations:
//! - The Java convert pre-pass (NulWriter) + toString
//!   re-walk collapses to one convert + write here
//!   (output-equivalent; the seen set carries the
//!   method index into the write pass).
//! - `writer.startMethod` / `appendNoHilight` have no
//!   plain-core writer hooks (port-wide drops).
//! - `scopeStack` is not threaded (the port convert
//!   builds its scope internally); the field is kept.
//! - `showMethodBodyId` shipped-default false branch
//!   omitted (Configuration stand-in).
//! - Missing method/body records degrade to the empty
//!   header (Java would throw).

mod arena_copy;
mod impl_extra;
mod params;
use crate::graph::method_render::to_source::{
    ConvertMethodBodyItemsInputs, ConvertMethodBodyItemsOutputs,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::dotted_chain::java_string_hash;
use crate::graph::avm2_instructions::Avm2Instruction;
use crate::graph::graph_target_item::PRECEDENCE_PRIMARY;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::scope_stack::ScopeStack;
use crate::graph::simple_value::SimpleValue;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::abc_indexing::AbcIndexing;
use crate::graph::convert_data::ConvertData;
use crate::graph::method_render::to_source::convert_method_body_items;

/// Trailing render inputs packed for `nested_items`.
pub(super) struct NestedItemsInputs<'a> {
    seen: &'a mut HashSet<i32>,
    call_stack: &'a [Rc<ash_abc_core::structured::MethodBody>],
    path: &'a str,
}

/// Nested-body conversion key (Java `NewFunctionAVM2Item.
/// appendTo` re-converts the body at
/// `NewFunctionAVM2Item.java:114-144` on every call; the
/// conversion is a pure function of these inputs, so
/// repeats within a thread share one conversion).
#[derive(PartialEq, Eq, Hash)]
struct NestedConvertKey {
    abc_ptr: usize,
    method_index: i32,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    path: String,
    swf_version: i32,
    local_class_index: i32,
    heuristic_local_names: bool,
    deobfuscation_mode: i32,
    seen_sorted: Vec<i32>,
    call_stack_methods: Vec<u32>,
    fully_qualified_names: Vec<String>,
    used_deobfuscations_sorted: Vec<String>,
    abc_index_addr: usize,
}

thread_local! {
    /// Converted nested bodies by key (entries keep their
    /// `Abc` alive so `abc_ptr` cannot be reused while
    /// cached; cleared wholesale past the cap).
    static NESTED_CONVERT_CACHE: RefCell<HashMap<NestedConvertKey, (Rc<Abc>, crate::ir::Body)>> =
        RefCell::new(HashMap::new());
}

const NESTED_CONVERT_CACHE_CAP: usize = 2048;

/// New-function item (Java `NewFunctionAVM2Item`).
#[derive(Debug)]
pub struct NewFunctionAvm2Item {
    avm2: Avm2ItemBase,
    /// Function name (Java `functionName`).
    pub function_name: String,
    /// Source path (Java `path`).
    pub path: String,
    /// Static flag (Java `isStatic`).
    pub is_static: bool,
    /// Script index (Java `scriptIndex`).
    pub script_index: i32,
    /// Class index (Java `classIndex`).
    pub class_index: i32,
    /// Wrapped ABC (Java `abc`, in-tree `Abc`).
    pub abc: Rc<Abc>,
    /// Method index (Java `methodIndex`).
    pub method_index: i32,
    /// Scope stack (Java `scopeStack`).
    pub scope_stack: Option<Rc<ScopeStack>>,
}

/// Read-only inputs of [`new`].
pub struct NewFunctionAvm2ItemInputs {
    pub instruction: Option<Rc<Avm2Instruction>>,
    pub line_start_ins: Option<Rc<Avm2Instruction>>,
    pub function_name: String,
    pub path: String,
    pub is_static: bool,
    pub script_index: i32,
    pub class_index: i32,
    pub abc: Rc<Abc>,
}

impl NewFunctionAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        method_index: i32,
        scope_stack: Option<Rc<ScopeStack>>,
        inputs: &NewFunctionAvm2ItemInputs,
    ) -> Self {
        let instruction = inputs.instruction.clone();
        let line_start_ins = inputs.line_start_ins.clone();
        let function_name = inputs.function_name.clone();
        let path = inputs.path.clone();
        let is_static = inputs.is_static;
        let script_index = inputs.script_index;
        let class_index = inputs.class_index;
        let abc = inputs.abc.clone();

        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            function_name,
            path,
            is_static,
            script_index,
            class_index,
            abc,
            method_index,
            scope_stack,
        }
    }

    /// Java `hashCode()` (`37`-based over function name
    /// and method index).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash = 37 * hash + java_string_hash(&self.function_name);
        hash = 37 * hash + self.method_index;
        hash
    }

    /// Converted nested body, cached per distinct input
    /// set (`NestedConvertKey`); the write pass still
    /// runs per render, so writer side effects are
    /// unchanged.
    fn nested_items(
        &self,
        body: &Rc<ash_abc_core::structured::MethodBody>,
        indexing: &AbcIndexing,
        shared: &SharedContext,
        state: &RenderState,
        args: NestedItemsInputs<'_>,
    ) -> crate::ir::Body {
        let NestedItemsInputs {
            seen,
            call_stack,
            path,
        } = args;
        let mut inner_convert_data = ConvertData::new();
        inner_convert_data.heuristic_local_names = shared.heuristic_local_names;
        inner_convert_data.deobfuscation_mode = shared.deobfuscation_mode;
        inner_convert_data
            .trait_convert_hooks
            .clone_from(&shared.trait_convert_hooks);
        let mut seen_sorted: Vec<i32> = seen.iter().copied().collect();
        seen_sorted.sort_unstable();
        let mut deobf_sorted: Vec<String> = state.used_deobfuscations.iter().cloned().collect();
        deobf_sorted.sort();
        let key = NestedConvertKey {
            abc_ptr: Rc::as_ptr(&self.abc).cast::<u8>() as usize,
            method_index: self.method_index,
            script_index: self.script_index,
            class_index: self.class_index,
            is_static: self.is_static,
            path: path.to_string(),
            swf_version: shared.swf_version,
            local_class_index: shared.class_index,
            heuristic_local_names: shared.heuristic_local_names,
            deobfuscation_mode: shared.deobfuscation_mode,
            seen_sorted,
            call_stack_methods: call_stack.iter().map(|b| b.method).collect(),
            fully_qualified_names: state
                .fully_qualified_names
                .iter()
                .map(ToString::to_string)
                .collect(),
            used_deobfuscations_sorted: deobf_sorted,
            abc_index_addr: shared.abc_index.as_ref().map_or(0, |index| {
                std::ptr::addr_of!(*index.as_ref()).cast::<()>() as usize
            }),
        };
        NESTED_CONVERT_CACHE.with(|cache| {
            if let Some((_, cached)) = cache.borrow().get(&key) {
                // Mirror the convert entry's seen insert.
                seen.insert(i32::try_from(body.method).unwrap_or(i32::MAX));
                return cached.clone();
            }
            let converted = convert_method_body_items(
                &state.fully_qualified_names,
                self.is_static,
                0,
                None,
                &state.used_deobfuscations,
                &ConvertMethodBodyItemsInputs {
                    abc: &self.abc,
                    abc_index: indexing,
                    body,
                    swf_version: shared.swf_version,
                    script_index: self.script_index,
                    class_index: self.class_index,
                    call_stack: call_stack.to_vec(),
                    path,
                },
                &mut ConvertMethodBodyItemsOutputs {
                    convert_data: &mut inner_convert_data,
                    seen_methods: seen,
                },
            );
            let mut cache = cache.borrow_mut();
            if cache.len() >= NESTED_CONVERT_CACHE_CAP {
                cache.clear();
            }
            cache.insert(key, (self.abc.clone(), converted.clone()));
            converted
        })
    }
}

impl Avm2Item for NewFunctionAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NewFunctionAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
