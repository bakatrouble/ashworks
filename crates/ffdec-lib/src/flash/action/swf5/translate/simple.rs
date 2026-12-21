// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simple SWF5/SWF6/SWF7 translations.

use crate::flash::action::action::Action;
use crate::flash::action::model::operations::{
    AddActionItem, BitAndActionItem, BitOrActionItem, BitXorActionItem, EqActionItem, GtActionItem,
    InstanceOfActionItem, LShiftActionItem, LtActionItem, ModuloActionItem, RShiftActionItem,
    StrictEqActionItem, StringGtActionItem, URShiftActionItem,
};
use crate::flash::action::model::{
    CastOpActionItem, DecrementActionItem, DeleteActionItem, EnumerateActionItem,
    EnumeratedValueActionItem, ExtendsActionItem, GetMemberActionItem, GetVariableActionItem,
    IncrementActionItem, TargetPathActionItem, ThrowActionItem, ToNumberActionItem,
    ToStringActionItem, TypeOfActionItem,
};
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::pop_required;

pub fn binary_version2(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    action: &dyn Action,
    stack: &mut TranslateStack,
) {
    let a = pop_required(stack);
    let b = pop_required(stack);
    let any = action.as_any();
    if any
        .downcast_ref::<crate::flash::action::swf5::ActionAdd2>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            AddActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(b)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(a)),
                true,
            ),
        )));
    } else if any
        .downcast_ref::<crate::flash::action::swf5::ActionEquals2>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            EqActionItem::new(src, line, b, a, true),
        )));
    } else if any
        .downcast_ref::<crate::flash::action::swf5::ActionLess2>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            LtActionItem::new(src, line, b, a, true),
        )));
    }
}

pub fn binary_plain(
    src: &Option<crate::graph::item_arena::SourceId>,
    line: &Option<crate::graph::item_arena::SourceId>,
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
    plain!(crate::flash::action::swf5::ActionBitAnd, BitAndActionItem);
    plain!(crate::flash::action::swf5::ActionBitOr, BitOrActionItem);
    if any
        .downcast_ref::<crate::flash::action::swf5::ActionBitXor>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            BitXorActionItem::new(
                *src,
                *line,
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(b)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(a)),
            ),
        )));
    }
    plain!(
        crate::flash::action::swf5::ActionBitLShift,
        LShiftActionItem
    );
    plain!(
        crate::flash::action::swf5::ActionBitRShift,
        RShiftActionItem
    );
    plain!(
        crate::flash::action::swf5::ActionBitURShift,
        URShiftActionItem
    );
    plain!(crate::flash::action::swf5::ActionModulo, ModuloActionItem);
    plain!(crate::flash::action::swf6::ActionGreater, GtActionItem);
    plain!(
        crate::flash::action::swf6::ActionInstanceOf,
        InstanceOfActionItem
    );
    plain!(
        crate::flash::action::swf6::ActionStrictEquals,
        StrictEqActionItem
    );
    plain!(
        crate::flash::action::swf6::ActionStringGreater,
        StringGtActionItem
    );
}

pub fn unary(
    src: &Option<crate::graph::item_arena::SourceId>,
    line: &Option<crate::graph::item_arena::SourceId>,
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
    un!(
        crate::flash::action::swf5::ActionIncrement,
        IncrementActionItem
    );
    un!(
        crate::flash::action::swf5::ActionDecrement,
        DecrementActionItem
    );
    un!(
        crate::flash::action::swf5::ActionToNumber,
        ToNumberActionItem
    );
    un!(
        crate::flash::action::swf5::ActionToString,
        ToStringActionItem
    );
    if any
        .downcast_ref::<crate::flash::action::swf5::ActionTypeOf>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            TypeOfActionItem::new(
                *src,
                *line,
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    operand,
                )),
            ),
        )));
    }
    un!(
        crate::flash::action::swf5::ActionTargetPath,
        TargetPathActionItem
    );
}

/// GetMember.
pub fn get_member(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
) {
    let member_name = pop_required(stack);
    let object = pop_required(stack);
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        GetMemberActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(object)),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                member_name,
            )),
        ),
    )));
}

/// Delete with object.
pub fn delete(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
) {
    let property_name = pop_required(stack);
    let object = pop_required(stack);
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        DeleteActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(object)),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                property_name,
            )),
        ),
    )));
}

/// Delete without object.
pub fn delete2(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
) {
    let property_name = pop_required(stack);
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        DeleteActionItem::with_optional_object(
            src,
            line,
            None,
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                property_name,
            )),
        ),
    )));
}

/// Enumerate (SWF5: wraps the object in a GetVariable).
pub fn enumerate(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let object = pop_required(stack);
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        EnumeratedValueActionItem::new(),
    )));
    stack.add_to_output(Box::new(EnumerateActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(Box::new(GetVariableActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(object)),
        ))),
    )));
}

/// Enumerate2 (SWF6).
pub fn enumerate2(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let object = pop_required(stack);
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        EnumeratedValueActionItem::new(),
    )));
    stack.add_to_output(Box::new(EnumerateActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(object)),
    )));
}

/// CastOp (SWF7).
pub fn cast_op(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
) {
    let object = pop_required(stack);
    let constructor = pop_required(stack);
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        CastOpActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                constructor,
            )),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(object)),
        ),
    )));
}

/// Extends output (SWF7).
pub fn extends(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let superclass = pop_required(stack);
    let subclass = pop_required(stack);
    stack.add_to_output(Box::new(ExtendsActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(subclass)),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(superclass)),
    )));
}

/// Throw output (SWF7).
pub fn throw(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let object = pop_required(stack);
    stack.add_to_output(Box::new(ThrowActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(object)),
    )));
}
