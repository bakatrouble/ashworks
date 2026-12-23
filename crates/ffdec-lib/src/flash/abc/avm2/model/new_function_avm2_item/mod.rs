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

mod copy_impl;
mod params;
use crate::flash::abc::types::method_body::source::MethodBodySourceFullArgs;
use crate::flash::abc::types::method_body::to_source::ConvertMethodBodyItemsArgs;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use ash_abc_core::structured::Abc;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::dotted_chain::java_string_hash;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::scope_stack::ScopeStack;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::flash::abc::avm2::avm2_code::method_asm::param_str_text;
use crate::flash::abc::avm2::avm2_code::method_asm::return_type_raw;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_body::convert_method_body_items;
use crate::flash::abc::types::method_body::method_body_source_full;
use crate::flash::abc::types::traits::trait_convert::script_pack::find_body_rc;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;

/// Trailing render inputs packed for `nested_items`.
struct NestedItemsArgs<'a> {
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

/// Arguments for [`new`].
pub struct NewFunctionAvm2ItemArgs {
    pub instruction: Option<Rc<Avm2Instruction>>,
    pub line_start_ins: Option<Rc<Avm2Instruction>>,
    pub function_name: String,
    pub path: String,
    pub is_static: bool,
    pub script_index: i32,
    pub class_index: i32,
    pub abc: Rc<Abc>,
    pub method_index: i32,
    pub scope_stack: Option<Rc<ScopeStack>>,
}

impl NewFunctionAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(args: NewFunctionAvm2ItemArgs) -> Self {
        let NewFunctionAvm2ItemArgs {
            instruction,
            line_start_ins,
            function_name,
            path,
            is_static,
            script_index,
            class_index,
            abc,
            method_index,
            scope_stack,
        } = args;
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
        args: NestedItemsArgs<'_>,
    ) -> crate::ir::Body {
        let NestedItemsArgs {
            seen,
            call_stack,
            path,
        } = args;
        let mut inner_convert_data = ConvertData::new();
        inner_convert_data.heuristic_local_names = shared.heuristic_local_names;
        inner_convert_data.deobfuscation_mode = shared.deobfuscation_mode;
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
            let converted = convert_method_body_items(ConvertMethodBodyItemsArgs {
                abc: &self.abc,
                abc_index: indexing,
                body,
                swf_version: shared.swf_version,
                script_index: self.script_index,
                class_index: self.class_index,
                convert_data: &mut inner_convert_data,
                call_stack: call_stack.to_vec(),
                path,
                fully_qualified_names: &state.fully_qualified_names,
                is_static: self.is_static,
                initializer_type: 0,
                init_traits: None,
                seen_methods: seen,
                used_deobfuscations: &state.used_deobfuscations,
            });
            let mut cache = cache.borrow_mut();
            if cache.len() >= NESTED_CONVERT_CACHE_CAP {
                cache.clear();
            }
            cache.insert(key, (self.abc.clone(), converted.clone()));
            converted
        })
    }
}

impl NewFunctionAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        if state.seen_methods.contains(&self.method_index) {
            let text = format!(
                "undefined /* recursive function reference (id={}) */",
                self.method_index
            );
            return ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Placeholder(text)));
        }
        // Java NewFunctionAVM2Item.appendTo (:114-144):
        // header via MethodInfo.getParamStr /
        // getReturnTypeStr, body via convert + toString.
        let body_rc = find_body_rc(&self.abc, self.method_index.cast_unsigned());
        let method = self
            .abc
            .methods
            .get(usize::try_from(self.method_index).unwrap_or(usize::MAX));
        let function_name = &self.function_name;
        let name_toks: String = if function_name.is_empty() {
            String::new()
        } else {
            format!(" {function_name}")
        };
        let pool = Avm2ConstantPool::new(self.abc.clone());
        let params_toks: String = if let (Some(method), Some(body)) = (method, body_rc.as_deref()) {
            param_str_text(
                &pool,
                &self.abc,
                method,
                Some(body),
                &state.fully_qualified_names,
            )
        } else {
            String::new()
        };
        let return_toks: String = method.map_or_else(String::new, |method| {
            return_type_raw(&pool, method, &state.fully_qualified_names)
        });
        let mut body_text = String::new();
        if let Some(body) = &body_rc {
            let empty_index;
            let indexing = if let Some(index) = &shared.abc_index {
                index.as_ref()
            } else {
                empty_index = AbcIndexing::new();
                &empty_index
            };
            let mut seen = state.seen_methods.clone();
            let mut call_stack = state.call_stack.clone();
            call_stack.push(body.clone());
            let path = format!("{}/inner", self.path);
            let items = self.nested_items(
                body,
                indexing,
                shared,
                state,
                NestedItemsArgs {
                    seen: &mut seen,
                    call_stack: &call_stack,
                    path: &path,
                },
            );
            // Java toString classIndex is localData.classIndex
            // (:138), not the item field used by convert above.
            body_text = method_body_source_full(MethodBodySourceFullArgs {
                abc: &self.abc,
                body,
                converted: &items,
                swf_version: shared.swf_version,
                script_index: self.script_index,
                class_index: shared.class_index,
                call_stack,
                fully_qualified_names: &state.fully_qualified_names,
                seen_methods: &seen,
                used_deobfuscations: &state.used_deobfuscations,
                heuristic_local_names: shared.heuristic_local_names,
                deobfuscation_mode: shared.deobfuscation_mode,
            });
        }
        match params::function_def(function_name, &params_toks, &return_toks, &body_text) {
            Some(def) => {
                ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Function(Box::new(def))))
            }
            None => ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Placeholder(format!(
                "function{name_toks}({params_toks}):{return_toks} {{\n{body_text}\n}}"
            )))),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        // Java: assuming isEmpty is called only for
        // commands — do not allow functions with empty
        // names as commands.
        self.function_name.is_empty()
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::from_chain(DottedChain::function())))
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<NewFunctionAvm2Item>()
            .is_some_and(|other_item| {
                self.method_index == other_item.method_index
                    && self.function_name == other_item.function_name
            })
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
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
