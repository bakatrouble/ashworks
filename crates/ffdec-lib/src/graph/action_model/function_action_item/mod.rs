// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `FunctionActionItem`: fields, `visit`,
//! printing, `getNeededSources`, result/newline hooks.
//! `toSource` is deferred with `ActionSourceGenerator`.
//! Deviations: boxed `variables`; null param names map to
//! empty (Java fallback); highlight/function hooks
//! dropped; scope swap runs on a cloned `LocalData`.

mod arena_copy;
mod function_target_item;
mod manual_clone;

use std::collections::HashMap;

use crate::graph::graph_target_item::PRECEDENCE_PRIMARY;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::simple_value::SimpleValue;

use super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::unit_arena::must_rc;

/// Whether getter/setter forms are decompiled (Java
/// `DECOMPILE_GET_SET`).
pub const DECOMPILE_GET_SET: bool = true;
/// Register of `this` parameter.
pub const REGISTER_THIS: i32 = 1;
/// Register of `arguments` parameter.
pub const REGISTER_ARGUMENTS: i32 = 2;
/// Register of `super` parameter.
pub const REGISTER_SUPER: i32 = 3;
/// Register of `_root` parameter (Java
/// `REGISTER_ROOT`).
pub const REGISTER_ROOT: i32 = 4;
/// Register of `_parent` parameter (Java
/// `REGISTER_PARENT`).
pub const REGISTER_PARENT: i32 = 5;
/// Register of `_global` parameter (Java
/// `REGISTER_GLOBAL`).
pub const REGISTER_GLOBAL: i32 = 6;

/// Function value (Java `FunctionActionItem`).
#[derive(Debug)]
pub struct FunctionActionItem {
    action_item: ActionItemBase,
    /// Getter form (Java `isGetter`).
    pub is_getter: bool,
    /// Setter form (Java `isSetter`).
    pub is_setter: bool,
    /// Body actions (Java `actions`).
    pub actions: Vec<ItemId>,
    /// Constant pool strings (Java `constants`).
    /// `Rc`-shared like the direct-value pool: immutable
    /// after construction, shared on clone.
    pub constants: std::rc::Rc<[String]>,
    /// Function name (Java `functionName`).
    pub function_name: String,
    /// Parameter names; empty = register fallback
    /// (Java `paramNames`, nulls mapped to empty).
    pub param_names: Vec<String>,
    /// Register names by register (Java `regNames`).
    pub reg_names: HashMap<i32, String>,
    /// Resolved function-name item (Java
    /// `calculatedFunctionName`).
    pub calculated_function_name: Option<ItemId>,
    /// Body uses `eval` (Java `hasEval`).
    pub has_eval: bool,
    /// First parameter register (Java `regStart`).
    pub reg_start: i32,
    variables: Vec<ItemId>,
    /// Inner functions (Java `innerFunctions`): arena ids
    /// of nested functions in `actions` (O(1) id copy on
    /// clone; deep clone measured 59 GB on one corpus body).
    inner_functions: Vec<ItemId>,
    /// Parameter positions (Java `paramPositions`).
    pub param_positions: Vec<i32>,
    /// Parameter registers (Java `paramRegisters`).
    pub param_registers: Option<Vec<i32>>,
}

/// Read-only inputs of [`new`].
pub struct FunctionActionItemInputs {
    pub instruction: Option<SourceId>,
    pub line_start_ins: Option<SourceId>,
    pub function_name: String,
    pub param_names: Vec<String>,
    pub reg_names: HashMap<i32, String>,
    pub actions: Vec<ItemId>,
    pub constants: Vec<String>,
    pub reg_start: i32,
}

impl FunctionActionItem {
    /// Constructs an empty function (Java no-arg
    /// constructor; null Java lists map to empty).
    #[must_use]
    pub fn new_empty() -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(None, None, PRECEDENCE_PRIMARY),
            is_getter: false,
            is_setter: false,
            actions: Vec::new(),
            constants: std::rc::Rc::from(Vec::new()),
            function_name: String::new(),
            param_names: Vec::new(),
            reg_names: HashMap::new(),
            calculated_function_name: None,
            has_eval: false,
            reg_start: 0,
            variables: Vec::new(),
            inner_functions: Vec::new(),
            param_positions: Vec::new(),
            param_registers: None,
        }
    }

    /// Full constructor (Java explicit constructor).
    #[must_use]
    pub fn new(
        variables: Vec<ItemId>,
        inner_functions: Vec<ItemId>,
        has_eval: bool,
        param_positions: Vec<i32>,
        param_registers: Option<Vec<i32>>,
        inputs: &FunctionActionItemInputs,
    ) -> Self {
        let instruction = inputs.instruction;
        let line_start_ins = inputs.line_start_ins;
        let function_name = inputs.function_name.clone();
        let param_names = inputs.param_names.clone();
        let reg_names = inputs.reg_names.clone();
        let actions = inputs.actions.clone();
        let constants = inputs.constants.clone();
        let reg_start = inputs.reg_start;

        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            is_getter: false,
            is_setter: false,
            actions,
            constants: std::rc::Rc::from(constants),
            function_name,
            param_names,
            reg_names,
            calculated_function_name: None,
            has_eval,
            reg_start,
            variables,
            inner_functions,
            param_positions,
            param_registers,
        }
    }

    /// Inner functions collected from a functions map
    /// (Java `translateContainer` funcList build).
    #[must_use]
    pub fn nested_function_items(functions: &HashMap<String, ItemId>) -> Vec<ItemId> {
        functions
            .values()
            .copied()
            .filter_map(|value| {
                must_rc(value)
                    .as_item::<FunctionActionItem>()
                    .map(|inner| alloc_current(Box::new(inner.arena_copy())))
            })
            .collect()
    }

    /// Adds a variable (Java `addVariable`): allocates
    /// into the unit arena (no-op without one; production
    /// callers always run inside a unit).
    pub fn add_variable(&mut self, variable: ItemId) {
        if let Some(arena) = current_arena() {
            let variable_box = clone_id(variable);
            let id = arena.borrow_mut().alloc(variable_box);
            self.variables.push(id);
        }
    }

    /// Variables (Java `getVariables`).
    #[must_use]
    pub fn get_variables(&self) -> &[ItemId] {
        &self.variables
    }

    /// Inner functions (Java `getInnerFunctions`).
    #[must_use]
    pub fn get_inner_functions(&self) -> &[ItemId] {
        &self.inner_functions
    }
}

impl ActionItem for FunctionActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for FunctionActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
