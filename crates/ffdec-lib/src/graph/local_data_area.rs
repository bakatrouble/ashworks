// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/LocalDataArea.java`: the AS1/2
//! execute interpreter state (operand stack,
//! variables, registers, withs, functions, jump
//! and return slots).
//!
//! Documented deviations: Java `Object` values
//! port as `ScriptValue` (see `script_value`
//! module doc); `localVariables` (Java
//! `HashMap`/`LinkedHashMap`) ports as
//! insertion-ordered pairs in both constructors;
//! `stackIsEmpty`/`pop`/`peek` on an empty stack
//! under `checkStackSize` return `undefined`
//! where Java throws `EmptyStackException`; the
//! concrete stack type is `FixItemCounterStack`
//! (Java declares `Stack` and downcasts).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::eval_value::EcmaValue;
use crate::numconv::fix_item_counter_stack::FixItemCounterStack;

use super::action_script_array::ActionScriptArray;
use super::action_script_function::ActionScriptFunction;
use super::action_script_object::ActionScriptObject;
use super::action_script_with::ActionScriptWith;
use super::display_object::DisplayObject;
use super::script_value::{value_to_number_as2, value_to_string};
use crate::flash::action::depth_state_object_adapter::DepthStateObjectAdapter;
use crate::flash::action::stage::Stage;

/// A runtime value in the execute model (Java
/// `Object`): primitive ECMA values plus shared
/// cells for the object-model classes.
#[derive(Debug, Clone)]
pub enum ScriptValue {
    /// Primitive ECMA value.
    Ecma(EcmaValue),
    /// Plain ActionScript object.
    Object(Rc<RefCell<ActionScriptObject>>),
    /// ActionScript function.
    Function(Rc<RefCell<ActionScriptFunction>>),
    /// ActionScript array.
    Array(Rc<RefCell<ActionScriptArray>>),
    /// Display object.
    Display(Rc<RefCell<DisplayObject>>),
    /// Stage.
    Stage(Rc<RefCell<Stage>>),
    /// Depth-state adapter.
    DepthAdapter(Rc<RefCell<DepthStateObjectAdapter>>),
}

impl ScriptValue {
    /// The `undefined` value (Java
    /// `Undefined.INSTANCE`).
    #[must_use]
    pub fn undefined() -> Self {
        ScriptValue::Ecma(EcmaValue::Undefined)
    }

    /// Whether this is the `undefined` value.
    #[must_use]
    pub fn is_undefined(&self) -> bool {
        matches!(self, ScriptValue::Ecma(EcmaValue::Undefined))
    }

    /// Wraps an ECMA primitive.
    #[must_use]
    pub fn ecma(value: EcmaValue) -> Self {
        ScriptValue::Ecma(value)
    }

    /// Wraps a plain object.
    #[must_use]
    pub fn object(object: ActionScriptObject) -> Self {
        ScriptValue::Object(Rc::new(RefCell::new(object)))
    }

    /// Wraps a function value.
    #[must_use]
    pub fn function(function: ActionScriptFunction) -> Self {
        ScriptValue::Function(Rc::new(RefCell::new(function)))
    }

    /// Wraps an array value.
    #[must_use]
    pub fn array(array: ActionScriptArray) -> Self {
        ScriptValue::Array(Rc::new(RefCell::new(array)))
    }

    /// Wraps a display object.
    #[must_use]
    pub fn display(display: DisplayObject) -> Self {
        ScriptValue::Display(Rc::new(RefCell::new(display)))
    }

    /// Wraps a stage cell.
    #[must_use]
    pub fn stage_cell(stage: Rc<RefCell<Stage>>) -> Self {
        ScriptValue::Stage(stage)
    }

    /// Wraps a depth-state adapter.
    #[must_use]
    pub fn depth_adapter(adapter: DepthStateObjectAdapter) -> Self {
        ScriptValue::DepthAdapter(Rc::new(RefCell::new(adapter)))
    }
}

/// Object variants compare by cell identity
/// (Java `==` on objects); primitives compare
/// structurally.
impl PartialEq for ScriptValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ScriptValue::Ecma(a), ScriptValue::Ecma(b)) => a == b,
            (ScriptValue::Object(a), ScriptValue::Object(b)) => Rc::ptr_eq(a, b),
            (ScriptValue::Function(a), ScriptValue::Function(b)) => Rc::ptr_eq(a, b),
            (ScriptValue::Array(a), ScriptValue::Array(b)) => Rc::ptr_eq(a, b),
            (ScriptValue::Display(a), ScriptValue::Display(b)) => Rc::ptr_eq(a, b),
            (ScriptValue::Stage(a), ScriptValue::Stage(b)) => Rc::ptr_eq(a, b),
            (ScriptValue::DepthAdapter(a), ScriptValue::DepthAdapter(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Default for ScriptValue {
    fn default() -> Self {
        ScriptValue::undefined()
    }
}

/// Local data area for ActionScript execution
/// (Java `LocalDataArea`).
pub struct LocalDataArea {
    /// Constant pool strings (Java `constantPool`).
    pub constant_pool: Option<Vec<String>>,
    /// Operand stack (Java `stack`; concrete
    /// `FixItemCounterStack` in the port).
    pub stack: FixItemCounterStack<ScriptValue>,
    /// Registered functions (Java `functions`).
    pub functions: Vec<Rc<RefCell<ActionScriptFunction>>>,
    /// Local variables in insertion order (Java
    /// `localVariables`).
    pub local_variables: Vec<(String, ScriptValue)>,
    /// Active with scopes (Java `withs`).
    pub withs: Vec<ActionScriptWith>,
    /// Local registers by index (Java
    /// `localRegisters`).
    pub local_registers: HashMap<i32, ScriptValue>,
    /// Target object (Java `target`, default the
    /// stage).
    pub target: ScriptValue,
    /// Stage (Java `stage`).
    pub stage: Rc<RefCell<Stage>>,
    /// Pending jump target address (Java `jump`).
    pub jump: Option<i64>,
    /// Return value (Java `returnValue`; `None`
    /// where Java holds `null`).
    pub return_value: Option<ScriptValue>,
    /// Execution exception message (Java
    /// `executionException`).
    pub execution_exception: Option<String>,
    /// Whether stack underflow is an error
    /// (Java `checkStackSize`, default true).
    pub check_stack_size: bool,
    /// Count of tolerated underflows (Java
    /// `undefinedCount`).
    pub undefined_count: i32,
}

impl LocalDataArea {
    /// Constructs a local data area (Java
    /// `(stage)` constructor).
    #[must_use]
    pub fn new(stage: Rc<RefCell<Stage>>) -> Self {
        Self::build(stage)
    }

    /// Constructs preserving variable order
    /// (Java `(stage, preserveVariableOrder)`;
    /// the port's pairs are always ordered).
    #[must_use]
    pub fn new_with_preserve_order(stage: Rc<RefCell<Stage>>, _preserve: bool) -> Self {
        Self::build(stage)
    }

    fn build(stage: Rc<RefCell<Stage>>) -> Self {
        let target = ScriptValue::Stage(stage.clone());
        Self {
            constant_pool: None,
            stack: FixItemCounterStack::new(),
            functions: Vec::new(),
            local_variables: Vec::new(),
            withs: Vec::new(),
            local_registers: HashMap::new(),
            target,
            stage,
            jump: None,
            return_value: None,
            execution_exception: None,
            check_stack_size: true,
            undefined_count: 0,
        }
    }

    /// Whether the stack is (observably) empty
    /// (Java `stackIsEmpty`).
    #[must_use]
    pub fn stack_is_empty(&self) -> bool {
        if !self.check_stack_size {
            return false;
        }
        self.stack.is_empty()
    }

    /// Whether the stack has at least `count`
    /// items (Java `stackHasMinSize`).
    #[must_use]
    pub fn stack_has_min_size(&self, count: i32) -> bool {
        if !self.check_stack_size {
            return true;
        }
        i32::try_from(self.stack.size()).unwrap_or(i32::MAX) >= count
    }

    /// Clears the area (Java `clear`).
    pub fn clear(&mut self) {
        self.constant_pool = None;
        self.stack.clear();
        self.local_variables.clear();
        self.local_registers.clear();
        self.withs.clear();
        self.functions.clear();
        self.stage.borrow_mut().display.object.clear();
        self.jump = None;
        self.return_value = None;
        self.execution_exception = None;
        self.target = ScriptValue::Stage(self.stage.clone());
        self.undefined_count = 0;
    }

    /// Pushes a value (Java `push`).
    pub fn push(&mut self, value: ScriptValue) -> ScriptValue {
        self.stack.push(value.clone());
        value
    }

    /// Peeks the top (Java `peek` with the
    /// `checkStackSize` undefined fallback).
    pub fn peek(&mut self) -> ScriptValue {
        if !self.check_stack_size && self.stack.is_empty() {
            self.undefined_count += 1;
            self.stack.push(ScriptValue::undefined());
            return ScriptValue::undefined();
        }
        self.stack
            .peek_top()
            .cloned()
            .unwrap_or_else(ScriptValue::undefined)
    }

    /// Pops the top (Java `pop` with the
    /// `checkStackSize` undefined fallback).
    pub fn pop(&mut self) -> ScriptValue {
        if !self.check_stack_size && self.stack.is_empty() {
            self.undefined_count += 1;
            return ScriptValue::undefined();
        }
        self.stack.pop().unwrap_or_else(ScriptValue::undefined)
    }

    /// Pops as number (Java `popAsNumber`).
    pub fn pop_as_number(&mut self) -> f64 {
        let value = self.pop();
        value_to_number_as2(&value)
    }

    /// Pops as string (Java `popAsString`).
    pub fn pop_as_string(&mut self) -> String {
        let value = self.pop();
        value_to_string(&value)
    }

    /// Variable lookup (Java map `get`).
    #[must_use]
    pub fn local_variable(&self, name: &str) -> Option<ScriptValue> {
        self.local_variables
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, value)| value.clone())
    }

    /// Whether a variable exists (Java map
    /// `containsKey`).
    #[must_use]
    pub fn has_local_variable(&self, name: &str) -> bool {
        self.local_variables.iter().any(|(n, _)| n == name)
    }

    /// Sets a variable (Java map `put`).
    pub fn set_local_variable(&mut self, name: &str, value: ScriptValue) {
        if let Some(existing) = self.local_variables.iter_mut().find(|(n, _)| n == name) {
            existing.1 = value;
        } else {
            self.local_variables.push((name.to_string(), value));
        }
    }
}

impl std::fmt::Debug for LocalDataArea {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalDataArea")
            .field("stack_size", &self.stack.size())
            .field("variables_count", &self.local_variables.len())
            .field("registers_count", &self.local_registers.len())
            .field("check_stack_size", &self.check_stack_size)
            .finish_non_exhaustive()
    }
}
