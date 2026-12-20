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

use std::any::Any;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::java_string_hash;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::model::local_data::LocalData;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// New-function item (Java `NewFunctionAVM2Item`).
#[derive(Debug, Clone)]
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

impl NewFunctionAvm2Item {
    /// Constructs the item (Java constructor).
    #[expect(clippy::too_many_arguments, reason = "Java constructor arity")]
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        function_name: String,
        path: String,
        is_static: bool,
        script_index: i32,
        class_index: i32,
        abc: Rc<Abc>,
        method_index: i32,
        scope_stack: Option<Rc<ScopeStack>>,
    ) -> Self {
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
}

impl GraphTargetItem for NewFunctionAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        if local_data.seen_methods.contains(&self.method_index) {
            writer.append("undefined /* recursive function reference (id=");
            writer.append_int(self.method_index);
            writer.append(") */");
            return;
        }
        // Java NewFunctionAVM2Item.appendTo (:114-144):
        // header via MethodInfo.getParamStr /
        // getReturnTypeStr, body via convert + toString.
        let body_rc = crate::flash::abc::types::traits::trait_convert::script_pack::find_body_rc(
            &self.abc,
            self.method_index.cast_unsigned(),
        );
        let method = self
            .abc
            .methods
            .get(usize::try_from(self.method_index).unwrap_or(usize::MAX));
        writer.append("function");
        if !self.function_name.is_empty() {
            writer.append(" ");
            writer.append(&self.function_name);
        }
        writer.append("(");
        let pool =
            crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool::new(self.abc.clone());
        if let (Some(method), Some(body)) = (method, body_rc.as_deref()) {
            crate::flash::abc::avm2::avm2_code::method_asm::write_param_str(
                writer,
                &pool,
                &self.abc,
                method,
                Some(body),
                &local_data.fully_qualified_names,
            );
        }
        writer.append("):");
        if let Some(method) = method {
            crate::flash::abc::avm2::avm2_code::method_asm::write_return_type_str(
                writer,
                &pool,
                method,
                &local_data.fully_qualified_names,
            );
        }
        writer.start_block();
        if let Some(body) = &body_rc {
            let empty_index;
            let indexing = if let Some(index) = &local_data.abc_index {
                index.as_ref()
            } else {
                empty_index =
                    crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing::new();
                &empty_index
            };
            let mut seen = local_data.seen_methods.clone();
            let mut call_stack = local_data.call_stack.clone();
            call_stack.push(body.clone());
            let path = format!("{}/inner", self.path);
            let mut inner_convert_data = crate::flash::abc::types::convert_data::ConvertData::new();
            inner_convert_data.heuristic_local_names = local_data.heuristic_local_names;
            inner_convert_data.deobfuscation_mode = local_data.deobfuscation_mode;
            let items = crate::flash::abc::types::method_body::convert_method_body_items(
                &self.abc,
                indexing,
                body,
                local_data.swf_version,
                self.script_index,
                self.class_index,
                &mut inner_convert_data,
                call_stack.clone(),
                &path,
                &local_data.fully_qualified_names,
                self.is_static,
                0,
                None,
                &mut seen,
                &local_data.used_deobfuscations,
            );
            // Java toString classIndex is localData.classIndex
            // (:138), not the item field used by convert above.
            crate::flash::abc::types::method_body::write_method_body_items_full(
                writer,
                &self.abc,
                body,
                &items,
                local_data.swf_version,
                self.script_index,
                local_data.class_index,
                call_stack,
                &local_data.fully_qualified_names,
                &seen,
                &local_data.used_deobfuscations,
                local_data.heuristic_local_names,
                local_data.deobfuscation_mode,
            );
        }
        writer.end_block();
    }

    fn is_empty(&self) -> bool {
        // Java: assuming isEmpty is called only for
        // commands — do not allow functions with empty
        // names as commands.
        self.function_name.is_empty()
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        Box::new(TypeItem::from_chain(
            crate::graph::dotted_chain::DottedChain::function(),
        ))
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<NewFunctionAvm2Item>()
            .is_some_and(|other_item| {
                self.method_index == other_item.method_index
                    && self.function_name == other_item.function_name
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
