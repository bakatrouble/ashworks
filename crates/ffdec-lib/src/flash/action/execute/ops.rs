// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arithmetic/bitwise/comparison/unary
//! `execute` bodies (Java per-action `execute`
//! delegating to the model items' static
//! `getResult`; the ported model result helpers
//! are reused over primitive-converted operands,
//! see `execute` module doc).

use crate::flash::EcmaValue;
use crate::flash::action::action::Action;
use crate::flash::action::model::operations::add_action_item::AddActionItem;
use crate::flash::action::model::operations::arithmetic::{
    divide_result, modulo_result, urshift_result,
};
use crate::flash::action::model::operations::bitwise::{bit_and_result, bit_or_result};
use crate::flash::action::model::operations::comparisons::eq_result;
use crate::flash::action::model::operations::relational::lt_result;
use crate::flash::action::model::unary_action_items::{ascii_to_char_result, char_to_ascii_result};
use crate::flash::action::swf4::{
    ActionAdd, ActionAnd, ActionAsciiToChar, ActionCharToAscii, ActionDivide, ActionEquals,
    ActionLess, ActionMBAsciiToChar, ActionMBStringLength, ActionMultiply, ActionNot, ActionOr,
    ActionStringAdd, ActionStringEquals, ActionStringLength, ActionStringLess, ActionSubtract,
    ActionToInteger,
};
use crate::flash::action::swf5::{
    ActionAdd2, ActionBitAnd, ActionBitLShift, ActionBitOr, ActionBitRShift, ActionBitURShift,
    ActionBitXor, ActionDecrement, ActionEquals2, ActionIncrement, ActionLess2, ActionModulo,
    ActionToNumber, ActionToString, ActionTypeOf,
};
use crate::flash::action::swf6::{ActionGreater, ActionStringGreater};
use crate::flash::ecma::{ecma_compare, to_number_as2};

use super::super::local_data_area::{LocalDataArea, ScriptValue};
use super::super::script_value::{value_to_ecma_primitive, value_typeof_name};

/// Pops right then left (Java `lda.pop()` order
/// in the two-operand bodies).
fn pop2(lda: &mut LocalDataArea) -> Option<(ScriptValue, ScriptValue)> {
    if !lda.stack_has_min_size(2) {
        return None;
    }
    let right = lda.pop();
    let left = lda.pop();
    Some((left, right))
}

/// Binary body over primitive-converted operands.
fn binary(
    lda: &mut LocalDataArea,
    result: impl FnOnce(&EcmaValue, &EcmaValue) -> EcmaValue,
) -> bool {
    let Some((left, right)) = pop2(lda) else {
        return false;
    };
    let left = value_to_ecma_primitive(&left);
    let right = value_to_ecma_primitive(&right);
    lda.push(ScriptValue::Ecma(result(&left, &right)));
    true
}

/// Unary body over the primitive-converted
/// operand.
fn unary(lda: &mut LocalDataArea, result: impl FnOnce(&EcmaValue) -> EcmaValue) -> bool {
    if lda.stack_is_empty() {
        return false;
    }
    let value = value_to_ecma_primitive(&lda.pop());
    lda.push(ScriptValue::Ecma(result(&value)));
    true
}

/// Dispatch for the arithmetic/comparison/unary
/// whitelist (`execute_op_action`).
pub fn execute_op_action(action: &dyn Action, lda: &mut LocalDataArea) -> bool {
    let any = action.as_any();
    if let Some(done) = execute_arith_ops(any, lda) {
        return done;
    }
    if let Some(done) = execute_bitwise_ops(any, lda) {
        return done;
    }
    if let Some(done) = execute_comparison_ops(any, lda) {
        return done;
    }
    if let Some(done) = execute_unary_ops(any, lda) {
        return done;
    }
    false
}

/// Binary arithmetic dispatch.
fn execute_arith_ops(any: &dyn std::any::Any, lda: &mut LocalDataArea) -> Option<bool> {
    // Binary arithmetic.
    if any.downcast_ref::<ActionAdd>().is_some() {
        return Some(binary(lda, |l, r| {
            AddActionItem::java_get_result(l, r, false)
        }));
    }
    if any.downcast_ref::<ActionAdd2>().is_some() {
        return Some(binary(lda, |l, r| {
            AddActionItem::java_get_result(l, r, true)
        }));
    }
    if any.downcast_ref::<ActionSubtract>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Number(to_number_as2(l) - to_number_as2(r))
        }));
    }
    if any.downcast_ref::<ActionMultiply>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Number(to_number_as2(l) * to_number_as2(r))
        }));
    }
    if any.downcast_ref::<ActionDivide>().is_some() {
        return Some(binary(lda, divide_result));
    }
    if any.downcast_ref::<ActionModulo>().is_some() {
        return Some(binary(lda, modulo_result));
    }
    if any.downcast_ref::<ActionAnd>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Bool(l.to_boolean() && r.to_boolean())
        }));
    }
    if any.downcast_ref::<ActionOr>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Bool(l.to_boolean() || r.to_boolean())
        }));
    }
    None
}

/// Bitwise dispatch.
fn execute_bitwise_ops(any: &dyn std::any::Any, lda: &mut LocalDataArea) -> Option<bool> {
    // Bitwise.
    if any.downcast_ref::<ActionBitAnd>().is_some() {
        return Some(binary(lda, bit_and_result));
    }
    if any.downcast_ref::<ActionBitOr>().is_some() {
        return Some(binary(lda, bit_or_result));
    }
    if any.downcast_ref::<ActionBitXor>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Number(f64::from(l.to_int32() ^ r.to_int32()))
        }));
    }
    if any.downcast_ref::<ActionBitLShift>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Number(f64::from(l.to_int32() << (r.to_int32() & 31)))
        }));
    }
    if any.downcast_ref::<ActionBitRShift>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Number(f64::from(l.to_int32() >> (r.to_int32() & 0x1f)))
        }));
    }
    if any.downcast_ref::<ActionBitURShift>().is_some() {
        return Some(binary(lda, urshift_result));
    }
    None
}

/// Comparison dispatch.
fn execute_comparison_ops(any: &dyn std::any::Any, lda: &mut LocalDataArea) -> Option<bool> {
    // Comparisons.
    if any.downcast_ref::<ActionEquals>().is_some() {
        return Some(binary(lda, |l, r| {
            eq_result(l, r, false).unwrap_or(EcmaValue::Bool(false))
        }));
    }
    if any.downcast_ref::<ActionEquals2>().is_some() {
        return Some(binary(lda, |l, r| {
            eq_result(l, r, true).unwrap_or(EcmaValue::Bool(false))
        }));
    }
    if any.downcast_ref::<ActionLess>().is_some() {
        return Some(binary(lda, |l, r| {
            lt_result(l, r, false).unwrap_or(EcmaValue::Undefined)
        }));
    }
    if any.downcast_ref::<ActionLess2>().is_some() {
        return Some(binary(lda, |l, r| {
            lt_result(l, r, true).unwrap_or(EcmaValue::Undefined)
        }));
    }
    if any.downcast_ref::<ActionGreater>().is_some() {
        return Some(binary(lda, |l, r| match ecma_compare(l, r) {
            None => EcmaValue::Undefined,
            Some(1) => EcmaValue::Bool(true),
            Some(_) => EcmaValue::Bool(false),
        }));
    }
    if any.downcast_ref::<ActionStringAdd>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Str(format!("{}{}", l.to_string_value(), r.to_string_value()))
        }));
    }
    if any.downcast_ref::<ActionStringEquals>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Bool(l.to_string_value() == r.to_string_value())
        }));
    }
    if any.downcast_ref::<ActionStringLess>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Bool(
                ecma_compare(
                    &EcmaValue::Str(l.to_string_value()),
                    &EcmaValue::Str(r.to_string_value()),
                ) == Some(-1),
            )
        }));
    }
    if any.downcast_ref::<ActionStringGreater>().is_some() {
        return Some(binary(lda, |l, r| {
            EcmaValue::Bool(
                ecma_compare(
                    &EcmaValue::Str(l.to_string_value()),
                    &EcmaValue::Str(r.to_string_value()),
                ) == Some(1),
            )
        }));
    }
    None
}

/// Unary dispatch.
fn execute_unary_ops(any: &dyn std::any::Any, lda: &mut LocalDataArea) -> Option<bool> {
    // Unary.
    if any.downcast_ref::<ActionNot>().is_some() {
        return Some(unary(lda, |v| EcmaValue::Bool(!v.to_boolean())));
    }
    if any.downcast_ref::<ActionToNumber>().is_some() {
        return Some(unary(lda, |v| EcmaValue::Number(to_number_as2(v))));
    }
    if any.downcast_ref::<ActionToString>().is_some() {
        return Some(unary(lda, |v| EcmaValue::Str(v.to_string_value())));
    }
    if any.downcast_ref::<ActionToInteger>().is_some() {
        return Some(unary(lda, |v| EcmaValue::Number(f64::from(v.to_int32()))));
    }
    if any.downcast_ref::<ActionTypeOf>().is_some() {
        if lda.stack_is_empty() {
            return Some(false);
        }
        let value = lda.pop();
        lda.push(ScriptValue::Ecma(value_typeof_name(&value)));
        return Some(true);
    }
    if any.downcast_ref::<ActionIncrement>().is_some() {
        return Some(unary(lda, |v| EcmaValue::Number(to_number_as2(v) + 1.0)));
    }
    if any.downcast_ref::<ActionDecrement>().is_some() {
        return Some(unary(lda, |v| EcmaValue::Number(to_number_as2(v) - 1.0)));
    }
    if any.downcast_ref::<ActionAsciiToChar>().is_some()
        || any.downcast_ref::<ActionMBAsciiToChar>().is_some()
    {
        return Some(unary(lda, |v| {
            ascii_to_char_result(v).unwrap_or_else(|| EcmaValue::Str(String::new()))
        }));
    }
    if any.downcast_ref::<ActionCharToAscii>().is_some() {
        return Some(unary(lda, |v| {
            char_to_ascii_result(v).unwrap_or(EcmaValue::Number(0.0))
        }));
    }
    if any.downcast_ref::<ActionStringLength>().is_some()
        || any.downcast_ref::<ActionMBStringLength>().is_some()
    {
        return Some(unary(lda, |v| {
            EcmaValue::Number(f64::from(
                i32::try_from(v.to_string_value().encode_utf16().count()).unwrap_or(i32::MAX),
            ))
        }));
    }
    None
}
