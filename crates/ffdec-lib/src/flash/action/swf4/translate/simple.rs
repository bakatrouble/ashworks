// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simple SWF4 translations (binary/unary ops, outputs).

use crate::flash::action::action::Action;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::operations::{
    AddActionItem, AndActionItem, DivideActionItem, EqActionItem, LtActionItem, MultiplyActionItem,
    OrActionItem, StringAddActionItem, StringEqActionItem, StringLtActionItem, SubtractActionItem,
};
use crate::flash::action::model::{
    AsciiToCharActionItem, CharToAsciiActionItem, CloneSpriteActionItem, MBAsciiToCharActionItem,
    MBCharToAsciiActionItem, MBStringExtractActionItem, MBStringLengthActionItem,
    RandomNumberActionItem, RemoveSpriteActionItem, StartDragActionItem, StopDragActionItem,
    StringExtractActionItem, StringLengthActionItem, ToIntegerActionItem, TraceActionItem,
};
use crate::flash::action::swf4::{ActionAdd, ActionEndDrag, ActionEquals};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::model::any_item::AnyItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::translate_stack::TranslateStack;

use super::pop_required;
use crate::flash::ecma::to_number_as2;

fn pops2(stack: &mut TranslateStack) -> (Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>) {
    // Java: a = pop (right), b = pop (left); item(b, a).
    let a = pop_required(stack);
    let b = pop_required(stack);
    (
        crate::graph::item_arena::clone_id(b),
        crate::graph::item_arena::clone_id(a),
    )
}

/// Binary ops whose constructor takes `version2`
/// (Add/Eq/Lt with `false` from SWF4 actions).
pub fn binary_version2(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    action: &dyn Action,
    stack: &mut TranslateStack,
) {
    let (left, right) = pops2(stack);
    let any = action.as_any();
    if any.downcast_ref::<ActionAdd>().is_some() {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            AddActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(left),
                crate::graph::item_arena::alloc_current(right),
                false,
            ),
        )));
    } else if any.downcast_ref::<ActionEquals>().is_some() {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            EqActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(left),
                crate::graph::item_arena::alloc_current(right),
                false,
            ),
        )));
    } else if any
        .downcast_ref::<crate::flash::action::swf4::ActionLess>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            LtActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(left),
                crate::graph::item_arena::alloc_current(right),
                false,
            ),
        )));
    }
}

/// Plain binary ops (no version2 argument).
pub fn binary_plain(
    src: &Option<crate::graph::item_arena::SourceId>,
    line: &Option<crate::graph::item_arena::SourceId>,
    action: &dyn Action,
    stack: &mut TranslateStack,
) {
    let (left, right) = pops2(stack);
    let any = action.as_any();
    macro_rules! plain {
        ($action:ty, $item:ty) => {
            if any.downcast_ref::<$action>().is_some() {
                stack.push(crate::graph::item_arena::alloc_current(Box::new(
                    <$item>::new(
                        src.clone(),
                        line.clone(),
                        crate::graph::item_arena::alloc_current(left.clone_box()),
                        crate::graph::item_arena::alloc_current(right.clone_box()),
                    ),
                )));
            }
        };
    }
    if any
        .downcast_ref::<crate::flash::action::swf4::ActionSubtract>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            SubtractActionItem::new(
                *src,
                *line,
                crate::graph::item_arena::alloc_current(left.clone_box()),
                crate::graph::item_arena::alloc_current(right.clone_box()),
            ),
        )));
    }
    plain!(
        crate::flash::action::swf4::ActionMultiply,
        MultiplyActionItem
    );
    plain!(crate::flash::action::swf4::ActionDivide, DivideActionItem);
    plain!(crate::flash::action::swf4::ActionAnd, AndActionItem);
    plain!(crate::flash::action::swf4::ActionOr, OrActionItem);
    if any
        .downcast_ref::<crate::flash::action::swf4::ActionStringAdd>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            StringAddActionItem::new(
                *src,
                *line,
                crate::graph::item_arena::alloc_current(left.clone_box()),
                crate::graph::item_arena::alloc_current(right.clone_box()),
            ),
        )));
    }
    plain!(
        crate::flash::action::swf4::ActionStringEquals,
        StringEqActionItem
    );
    plain!(
        crate::flash::action::swf4::ActionStringLess,
        StringLtActionItem
    );
}

/// Unary ops over one operand.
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
        crate::flash::action::swf4::ActionStringLength,
        StringLengthActionItem
    );
    if any
        .downcast_ref::<crate::flash::action::swf4::ActionMBStringLength>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            MBStringLengthActionItem::new(
                *src,
                *line,
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    operand,
                )),
            ),
        )));
    }
    un!(
        crate::flash::action::swf4::ActionAsciiToChar,
        AsciiToCharActionItem
    );
    un!(
        crate::flash::action::swf4::ActionCharToAscii,
        CharToAsciiActionItem
    );
    un!(
        crate::flash::action::swf4::ActionMBAsciiToChar,
        MBAsciiToCharActionItem
    );
    un!(
        crate::flash::action::swf4::ActionMBCharToAscii,
        MBCharToAsciiActionItem
    );
    un!(
        crate::flash::action::swf4::ActionToInteger,
        ToIntegerActionItem
    );
    if any
        .downcast_ref::<crate::flash::action::swf4::ActionRandomNumber>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            RandomNumberActionItem::new(
                *src,
                *line,
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    operand,
                )),
            ),
        )));
    }
}

/// String extract (value, index, count pops).
pub fn extract3(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    action: &dyn Action,
    stack: &mut TranslateStack,
) {
    let count = pop_required(stack);
    let index = pop_required(stack);
    let value = pop_required(stack);
    if action
        .as_any()
        .downcast_ref::<crate::flash::action::swf4::ActionStringExtract>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            StringExtractActionItem::new(
                src,
                line,
                crate::graph::item_arena::clone_id(value),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(index)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(count)),
            ),
        )));
    } else if action
        .as_any()
        .downcast_ref::<crate::flash::action::swf4::ActionMBStringExtract>()
        .is_some()
    {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            MBStringExtractActionItem::new(
                src,
                line,
                crate::graph::item_arena::clone_id(value),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(index)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(count)),
            ),
        )));
    }
}

/// Pop with literal elision (Java `ActionPop`).
pub fn pop(stack: &mut TranslateStack, _output: &mut Vec<ItemId>) {
    let value = pop_required(stack);
    let literal = crate::graph::unit_arena::must_rc(value)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(|item| item.is_compile_time() && !item.is_variable_computed());
    let elided = crate::graph::unit_arena::must_rc(value)
        .as_any()
        .downcast_ref::<AnyItem>()
        .is_some()
        || crate::graph::unit_arena::must_rc(value)
            .as_any()
            .downcast_ref::<TrueItem>()
            .is_some()
        || crate::graph::unit_arena::must_rc(value)
            .as_any()
            .downcast_ref::<FalseItem>()
            .is_some()
        || literal;
    if !elided {
        stack.add_to_output(crate::graph::item_arena::clone_id(value));
    }
}

/// Output one popped operand (Trace/RemoveSprite).
pub fn output1(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    action: &dyn Action,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let operand = pop_required(stack);
    if action
        .as_any()
        .downcast_ref::<crate::flash::action::swf4::ActionTrace>()
        .is_some()
    {
        stack.add_to_output(Box::new(TraceActionItem::new(
            src,
            line,
            crate::graph::item_arena::clone_id(operand),
        )));
    } else if action
        .as_any()
        .downcast_ref::<crate::flash::action::swf4::ActionRemoveSprite>()
        .is_some()
    {
        stack.add_to_output(Box::new(RemoveSpriteActionItem::new(
            src,
            line,
            crate::graph::item_arena::clone_id(operand),
        )));
    }
}

/// Output a constructed item with no pops (EndDrag).
pub fn output0(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    action: &dyn Action,
    stack: &mut TranslateStack,
) {
    if action.as_any().downcast_ref::<ActionEndDrag>().is_some() {
        stack.add_to_output(Box::new(StopDragActionItem::new(src, line)));
    }
}

/// CloneSprite pops (depth, source, target).
pub fn clone_sprite(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let depth = pop_required(stack);
    let source = pop_required(stack);
    let target = pop_required(stack);
    stack.add_to_output(Box::new(CloneSpriteActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(source)),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(target)),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(depth)),
    )));
}

/// StartDrag pops with the zero-constrain check.
pub fn start_drag(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let target = pop_required(stack);
    let lock_center = pop_required(stack);
    let constrain = pop_required(stack);
    let literal_constrain = crate::graph::unit_arena::must_rc(constrain)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some()
        || crate::graph::unit_arena::must_rc(constrain)
            .as_any()
            .downcast_ref::<TrueItem>()
            .is_some()
        || crate::graph::unit_arena::must_rc(constrain)
            .as_any()
            .downcast_ref::<FalseItem>()
            .is_some();
    // Java Double.compare(result, 0) == 0.
    let has_constrains = !(literal_constrain
        && crate::graph::item_arena::with_item(constrain, |item| item.get_result())
            .unwrap_or_default()
            .is_some_and(|result| to_number_as2(&result).to_bits() == 0.0f64.to_bits()));
    let (x1, y1, x2, y2) = if has_constrains {
        let y2 = pop_required(stack);
        let x2 = pop_required(stack);
        let y1 = pop_required(stack);
        let x1 = pop_required(stack);
        (Some(x1), Some(y1), Some(x2), Some(y2))
    } else {
        (None, None, None, None)
    };
    stack.add_to_output(Box::new(StartDragActionItem::new(
        src,
        line,
        target,
        lock_center,
        constrain,
        x1,
        y1,
        x2,
        y2,
    )));
}
