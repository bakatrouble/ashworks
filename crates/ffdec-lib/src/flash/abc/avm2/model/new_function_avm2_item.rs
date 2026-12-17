// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (partial printing) of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NewFunctionAVM2Item`.
//!
//! The Java `appendTo` renders the parameter list,
//! return type and body through `MethodBody.convert` /
//! `toString` and `MethodInfo.getParamStr` — those land
//! with the `AVM2Code` / `MethodInfo` slices, so the
//! body printing is deferred: non-recursive items print
//! the `function<name>()` header with an empty block
//! (documented PARTIAL). The recursive-reference branch
//! ports faithfully. The Java `ABC` field maps to the
//! in-tree `Abc`; `ScopeStack` is held by `Rc` reference
//! as in Java.

use std::any::Any;
use std::rc::Rc;

use abc::structured::Abc;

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
    #[allow(clippy::too_many_arguments, reason = "Java constructor arity")]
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
        // Deferred with the AVM2Code/MethodInfo slices:
        // parameter list, return type and body printing.
        writer.append("function");
        if !self.function_name.is_empty() {
            writer.append(" ");
            writer.append(&self.function_name);
        }
        writer.append("()");
        writer.start_block();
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
