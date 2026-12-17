// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of the per-action
//! `execute(LocalDataArea)` bodies (Java
//! `Action.execute` is abstract; each action
//! class implements it): dispatch + stack-shape
//! bodies here, arithmetic/bitwise/comparison
//! result bodies in `ops` (they delegate to the
//! model items' Java `getResult` statics, ported
//! in the 6e-63..6e-65 model slices).
//!
//! Only the `ActionDeobfuscator.executeActions`
//! whitelist is ported (the interpreter breaks
//! before `execute` on any other action); the
//! remaining bodies land with their consumers.
//! Object operands convert through the
//! `"[object Object]"` primitive stand-in (see
//! `script_value` module doc).

/// Arithmetic/bitwise/comparison/unary result
/// bodies.
pub mod ops;

use crate::flash::EcmaValue;
use crate::flash::action::action::Action;
use crate::flash::action::special::ActionEnd;
use crate::flash::action::swf4::ActionGetVariable;
use crate::flash::action::swf4::ActionPop;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::ActionDefineLocal;
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::action::swf5::register::ActionReturn;

use super::local_data_area::{LocalDataArea, ScriptValue};
use super::script_value::{value_to_number_as2, value_to_string};

/// Re-exported `Action.MAX_UNKNOWN_ARGUMENTS`
/// (Java `Action.java:117`).
pub use super::action::MAX_UNKNOWN_ARGUMENTS;

/// Literal push value to ECMA primitive (Java
/// pushes the raw boxed value).
#[allow(
    clippy::cast_precision_loss,
    reason = "Java Long->double conversion is lossy the same way"
)]
pub(crate) fn literal_to_ecma(value: &PushValue) -> EcmaValue {
    match value {
        PushValue::Str(text) => EcmaValue::Str(text.clone()),
        PushValue::Float(number) => EcmaValue::Number(f64::from(*number)),
        PushValue::Null => EcmaValue::Null,
        PushValue::Bool(flag) => EcmaValue::Bool(*flag),
        PushValue::Double(number) => EcmaValue::Number(*number),
        PushValue::Int(number) => EcmaValue::Number(*number as f64),
        PushValue::Undefined | PushValue::Register(_) | PushValue::Constant(_) => {
            EcmaValue::Undefined
        }
    }
}

/// `ActionPush.execute`: pushes every value,
/// resolving constants through the active pool
/// (Java `ConstantIndex.toStringNoQ(pool, true)`)
/// and registers through `localRegisters`.
fn execute_push(push: &ActionPush, lda: &mut LocalDataArea) -> bool {
    for value in &push.values {
        let script_value = match value {
            PushValue::Constant(index) => {
                let pool = lda.constant_pool.as_ref().or(push.constant_pool.as_ref());
                let resolved = pool
                    .and_then(|pool| usize::try_from(index.index).ok().and_then(|i| pool.get(i)))
                    .map_or_else(|| format!("constant{}", index.index), Clone::clone);
                ScriptValue::Ecma(EcmaValue::Str(resolved))
            }
            PushValue::Register(register) => lda
                .local_registers
                .get(&register.number)
                .cloned()
                .unwrap_or_else(ScriptValue::undefined),
            literal => ScriptValue::Ecma(literal_to_ecma(literal)),
        };
        lda.push(script_value);
    }
    true
}

/// `ActionPop.execute`.
fn execute_pop(lda: &mut LocalDataArea) -> bool {
    if lda.stack_is_empty() {
        return false;
    }
    lda.pop();
    true
}

/// `ActionPushDuplicate.execute`.
fn execute_push_duplicate(lda: &mut LocalDataArea) -> bool {
    if lda.stack_is_empty() {
        return false;
    }
    let value = lda.peek();
    lda.push(value);
    true
}

/// `ActionIf.execute`.
fn execute_if(if_action: &ActionIf, lda: &mut LocalDataArea) -> bool {
    if lda.stack_is_empty() {
        return false;
    }
    let condition = lda.pop();
    if super::script_value::value_to_boolean(&condition) {
        lda.jump = Some(if_action.get_target_address());
    }
    true
}

/// `ActionJump.execute`.
fn execute_jump(jump: &ActionJump, lda: &mut LocalDataArea) -> bool {
    lda.jump = Some(jump.get_target_address());
    true
}

/// `ActionGetVariable.execute`.
fn execute_get_variable(lda: &mut LocalDataArea) -> bool {
    if lda.stack_is_empty() {
        return false;
    }
    let name = value_to_string(&lda.pop());
    let value = lda
        .local_variable(&name)
        .unwrap_or_else(ScriptValue::undefined);
    lda.push(value);
    true
}

/// `ActionSetVariable.execute` /
/// `ActionDefineLocal.execute` (identical bodies).
fn execute_set_variable(lda: &mut LocalDataArea) -> bool {
    if !lda.stack_has_min_size(2) {
        return false;
    }
    let value = lda.pop();
    let name = value_to_string(&lda.pop());
    lda.set_local_variable(&name, value);
    true
}

/// `ActionConstantPool.execute`.
fn execute_constant_pool(pool_action: &ActionConstantPool, lda: &mut LocalDataArea) -> bool {
    lda.constant_pool = Some(pool_action.constant_pool.clone());
    true
}

/// `ActionReturn.execute`.
fn execute_return(lda: &mut LocalDataArea) -> bool {
    if lda.stack_is_empty() {
        return false;
    }
    lda.return_value = Some(lda.pop());
    true
}

/// `ActionEnd.execute`.
fn execute_end(lda: &mut LocalDataArea) -> bool {
    lda.return_value = Some(ScriptValue::undefined());
    true
}

/// `ActionInitArray.execute`: pops a count, then
/// that many values into a fresh array (pop
/// order preserved, as upstream).
#[allow(
    clippy::cast_possible_truncation,
    reason = "Java (int)(double) cast saturates the same way in Rust float-to-int casts"
)]
fn execute_init_array(lda: &mut LocalDataArea) -> bool {
    if lda.stack_is_empty() {
        return false;
    }
    let num = value_to_number_as2(&lda.pop()) as i32;
    if num > MAX_UNKNOWN_ARGUMENTS && num > i32::try_from(lda.stack.size()).unwrap_or(i32::MAX) {
        return false;
    }
    if !lda.stack_has_min_size(num) {
        return false;
    }
    let mut array = super::action_script_array::ActionScriptArray::new();
    let mut i = 0;
    while i < num {
        let value = lda.pop();
        array.append_value(value);
        i += 1;
    }
    lda.push(ScriptValue::array(array));
    true
}

/// `ActionInitObject.execute`: pops a pair count,
/// then name/value pairs into a fresh object.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Java (int)(double) cast saturates the same way in Rust float-to-int casts"
)]
fn execute_init_object(lda: &mut LocalDataArea) -> bool {
    if lda.stack_is_empty() {
        return false;
    }
    let num = value_to_number_as2(&lda.pop()) as i32;
    if num > MAX_UNKNOWN_ARGUMENTS && num > i32::try_from(lda.stack.size()).unwrap_or(i32::MAX) / 2
    {
        return false;
    }
    if !lda.stack_has_min_size(num.saturating_mul(2)) {
        return false;
    }
    let mut object = super::action_script_object::ActionScriptObject::new();
    let mut i = 0;
    while i < num {
        let value = lda.pop();
        let name = lda.pop_as_string();
        object.set_own_member(&name, value);
        i += 1;
    }
    lda.push(ScriptValue::object(object));
    true
}

/// `ActionCallFunction.execute`: finds the named
/// function in `lda.functions` and calls it on
/// the stage (upstream `callFunction` is a TODO
/// stub returning `undefined`); unknown names
/// return `true` without pushing, as upstream.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Java (int)(double) cast saturates the same way in Rust float-to-int casts"
)]
fn execute_call_function(lda: &mut LocalDataArea) -> bool {
    let function_name = lda.pop_as_string();
    let num_args = lda.pop_as_number() as i32;
    let mut args: Vec<ScriptValue> = Vec::new();
    let mut i = 0;
    while i < num_args {
        args.push(lda.pop());
        i += 1;
    }
    let found = lda
        .functions
        .iter()
        .find(|function| function.borrow().get_function_name() == function_name);
    if let Some(function) = found {
        let (offset, length, reg_names) = {
            let function = function.borrow();
            (
                function.get_function_offset(),
                function.get_function_length(),
                function.get_func_reg_names().clone(),
            )
        };
        let result = lda.stage.borrow_mut().display.call_function(
            offset,
            length,
            &args,
            &reg_names,
            &ScriptValue::undefined(),
        );
        lda.push(result);
    }
    true
}

/// Executes one action (Java `action.execute(lda)`
/// dispatch for the deobfuscator whitelist).
#[allow(
    clippy::cognitive_complexity,
    reason = "Java whitelist dispatch transcribed as a type chain"
)]
pub fn execute_action(action: &dyn Action, lda: &mut LocalDataArea) -> bool {
    let any = action.as_any();
    if let Some(push) = any.downcast_ref::<ActionPush>() {
        return execute_push(push, lda);
    }
    if let Some(if_action) = any.downcast_ref::<ActionIf>() {
        return execute_if(if_action, lda);
    }
    if let Some(jump) = any.downcast_ref::<ActionJump>() {
        return execute_jump(jump, lda);
    }
    if let Some(pool) = any.downcast_ref::<ActionConstantPool>() {
        return execute_constant_pool(pool, lda);
    }
    if any.downcast_ref::<ActionReturn>().is_some() {
        return execute_return(lda);
    }
    if any.downcast_ref::<ActionEnd>().is_some() {
        return execute_end(lda);
    }
    if any.downcast_ref::<ActionPop>().is_some() {
        return execute_pop(lda);
    }
    if any
        .downcast_ref::<crate::flash::action::swf5::ActionPushDuplicate>()
        .is_some()
    {
        return execute_push_duplicate(lda);
    }
    if any.downcast_ref::<ActionGetVariable>().is_some() {
        return execute_get_variable(lda);
    }
    if any
        .downcast_ref::<crate::flash::action::swf4::ActionSetVariable>()
        .is_some()
    {
        return execute_set_variable(lda);
    }
    if any.downcast_ref::<ActionDefineLocal>().is_some() {
        return execute_set_variable(lda);
    }
    if any
        .downcast_ref::<crate::flash::action::swf5::ActionInitArray>()
        .is_some()
    {
        return execute_init_array(lda);
    }
    if any
        .downcast_ref::<crate::flash::action::swf5::ActionInitObject>()
        .is_some()
    {
        return execute_init_object(lda);
    }
    if any
        .downcast_ref::<crate::flash::action::swf5::ActionCallFunction>()
        .is_some()
    {
        return execute_call_function(lda);
    }
    ops::execute_op_action(action, lda)
}
