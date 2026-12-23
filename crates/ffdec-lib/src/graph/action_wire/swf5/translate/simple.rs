// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simple SWF5/SWF6/SWF7 translations.

use crate::flash::action::action::Action;
use crate::graph::action_model::operations::{
    AddActionItem, BitAndActionItem, BitOrActionItem, BitXorActionItem, EqActionItem, GtActionItem,
    InstanceOfActionItem, LShiftActionItem, LtActionItem, ModuloActionItem, RShiftActionItem,
    StrictEqActionItem, StringGtActionItem, URShiftActionItem,
};
use crate::graph::action_model::{
    CastOpActionItem, DecrementActionItem, DeleteActionItem, EnumerateActionItem,
    EnumeratedValueActionItem, ExtendsActionItem, GetMemberActionItem, GetVariableActionItem,
    IncrementActionItem, TargetPathActionItem, ThrowActionItem, ToNumberActionItem,
    ToStringActionItem, TypeOfActionItem,
};
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::pop_required;
use crate::graph::action_wire::swf5::ActionAdd2;
use crate::graph::action_wire::swf5::ActionBitAnd;
use crate::graph::action_wire::swf5::ActionBitLShift;
use crate::graph::action_wire::swf5::ActionBitOr;
use crate::graph::action_wire::swf5::ActionBitRShift;
use crate::graph::action_wire::swf5::ActionBitURShift;
use crate::graph::action_wire::swf5::ActionBitXor;
use crate::graph::action_wire::swf5::ActionDecrement;
use crate::graph::action_wire::swf5::ActionEquals2;
use crate::graph::action_wire::swf5::ActionIncrement;
use crate::graph::action_wire::swf5::ActionLess2;
use crate::graph::action_wire::swf5::ActionModulo;
use crate::graph::action_wire::swf5::ActionTargetPath;
use crate::graph::action_wire::swf5::ActionToNumber;
use crate::graph::action_wire::swf5::ActionToString;
use crate::graph::action_wire::swf5::ActionTypeOf;
use crate::graph::action_wire::swf6::ActionGreater;
use crate::graph::action_wire::swf6::ActionInstanceOf;
use crate::graph::action_wire::swf6::ActionStrictEquals;
use crate::graph::action_wire::swf6::ActionStringGreater;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;

pub fn binary_version2(
    src: Option<SourceId>,
    line: Option<SourceId>,
    action: &dyn Action,
    stack: &mut TranslateStack,
) {
    let a = pop_required(stack);
    let b = pop_required(stack);
    let any = action.as_any();
    if any.downcast_ref::<ActionAdd2>().is_some() {
        stack.push(alloc_current(Box::new(AddActionItem::new(
            src, line, b, a, true,
        ))));
    } else if any.downcast_ref::<ActionEquals2>().is_some() {
        stack.push(alloc_current(Box::new(EqActionItem::new(
            src, line, b, a, true,
        ))));
    } else if any.downcast_ref::<ActionLess2>().is_some() {
        stack.push(alloc_current(Box::new(LtActionItem::new(
            src, line, b, a, true,
        ))));
    }
}

pub fn binary_plain(
    src: &Option<SourceId>,
    line: &Option<SourceId>,
    action: &dyn Action,
    stack: &mut TranslateStack,
) {
    let a = pop_required(stack);
    let b = pop_required(stack);
    let any = action.as_any();
    macro_rules! plain {
        ($action:ty, $item:ty) => {
            if any.downcast_ref::<$action>().is_some() {
                stack.push(crate::graph::item_arena::alloc_current(Box::new(
                    <$item>::new(src.clone(), line.clone(), b, a),
                )));
            }
        };
    }
    plain!(ActionBitAnd, BitAndActionItem);
    plain!(ActionBitOr, BitOrActionItem);
    if any.downcast_ref::<ActionBitXor>().is_some() {
        stack.push(alloc_current(Box::new(BitXorActionItem::new(
            *src, *line, b, a,
        ))));
    }
    plain!(ActionBitLShift, LShiftActionItem);
    plain!(ActionBitRShift, RShiftActionItem);
    plain!(ActionBitURShift, URShiftActionItem);
    plain!(ActionModulo, ModuloActionItem);
    plain!(ActionGreater, GtActionItem);
    plain!(ActionInstanceOf, InstanceOfActionItem);
    plain!(ActionStrictEquals, StrictEqActionItem);
    plain!(ActionStringGreater, StringGtActionItem);
}

pub fn unary(
    src: &Option<SourceId>,
    line: &Option<SourceId>,
    action: &dyn Action,
    stack: &mut TranslateStack,
) {
    let operand = pop_required(stack);
    let any = action.as_any();
    macro_rules! un {
        ($action:ty, $item:ty) => {
            if any.downcast_ref::<$action>().is_some() {
                stack.push(crate::graph::item_arena::alloc_current(Box::new(
                    <$item>::new(src.clone(), line.clone(), operand),
                )));
            }
        };
    }
    un!(ActionIncrement, IncrementActionItem);
    un!(ActionDecrement, DecrementActionItem);
    un!(ActionToNumber, ToNumberActionItem);
    un!(ActionToString, ToStringActionItem);
    if any.downcast_ref::<ActionTypeOf>().is_some() {
        stack.push(alloc_current(Box::new(TypeOfActionItem::new(
            *src, *line, operand,
        ))));
    }
    un!(ActionTargetPath, TargetPathActionItem);
}

/// GetMember.
pub fn get_member(src: Option<SourceId>, line: Option<SourceId>, stack: &mut TranslateStack) {
    let member_name = pop_required(stack);
    let object = pop_required(stack);
    stack.push(alloc_current(Box::new(GetMemberActionItem::new(
        src,
        line,
        object,
        member_name,
    ))));
}

/// Delete with object.
pub fn delete(src: Option<SourceId>, line: Option<SourceId>, stack: &mut TranslateStack) {
    let property_name = pop_required(stack);
    let object = pop_required(stack);
    stack.push(alloc_current(Box::new(DeleteActionItem::new(
        src,
        line,
        object,
        property_name,
    ))));
}

/// Delete without object.
pub fn delete2(src: Option<SourceId>, line: Option<SourceId>, stack: &mut TranslateStack) {
    let property_name = pop_required(stack);
    stack.push(alloc_current(Box::new(
        DeleteActionItem::with_optional_object(src, line, None, property_name),
    )));
}

/// Enumerate (SWF5: wraps the object in a GetVariable).
pub fn enumerate(
    src: Option<SourceId>,
    line: Option<SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let object = pop_required(stack);
    stack.push(alloc_current(Box::new(EnumeratedValueActionItem::new())));
    stack.add_to_output(alloc_current(Box::new(EnumerateActionItem::new(
        src,
        line,
        alloc_current(Box::new(GetVariableActionItem::new(src, line, object))),
    ))));
}

/// Enumerate2 (SWF6).
pub fn enumerate2(
    src: Option<SourceId>,
    line: Option<SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let object = pop_required(stack);
    stack.push(alloc_current(Box::new(EnumeratedValueActionItem::new())));
    stack.add_to_output(alloc_current(Box::new(EnumerateActionItem::new(
        src, line, object,
    ))));
}

/// CastOp (SWF7).
pub fn cast_op(src: Option<SourceId>, line: Option<SourceId>, stack: &mut TranslateStack) {
    let object = pop_required(stack);
    let constructor = pop_required(stack);
    stack.push(alloc_current(Box::new(CastOpActionItem::new(
        src,
        line,
        constructor,
        object,
    ))));
}

/// Extends output (SWF7).
pub fn extends(
    src: Option<SourceId>,
    line: Option<SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let superclass = pop_required(stack);
    let subclass = pop_required(stack);
    stack.add_to_output(alloc_current(Box::new(ExtendsActionItem::new(
        src, line, subclass, superclass,
    ))));
}

/// Throw output (SWF7).
pub fn throw(
    src: Option<SourceId>,
    line: Option<SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let object = pop_required(stack);
    stack.add_to_output(alloc_current(Box::new(ThrowActionItem::new(
        src, line, object,
    ))));
}
