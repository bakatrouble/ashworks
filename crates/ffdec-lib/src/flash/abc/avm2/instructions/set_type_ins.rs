// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.SetTypeIns`
//! (static helpers; `handleResult` ports only the
//! reachable prefix — upstream returns unconditionally
//! after `stack.addToOutput(result)`, so the tail below
//! that return is dead code and is not ported).
//! Java shares item objects between `value` and
//! `result.value`; the port's callers pass a clone into
//! the result item (port-wide clone limitation), and
//! the identity comparisons against the peeked stack
//! item use structural value equality.

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::model::avm2_item::{must_stay_intact1, must_stay_intact2};
use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::item_arena::ItemId;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::type_item::TypeItem;

/// Whether `item` is the unbounded type (Java
/// `TypeItem.UNBOUNDED` equals).
fn is_unbounded(item: &dyn GraphTargetItem) -> bool {
    item.as_any().downcast_ref::<UnboundedTypeItem>().is_some()
}

/// Whether two type items are equal (Java
/// `GraphTargetItem.equals` on type items).
fn type_equals(a: &dyn GraphTargetItem, b: &dyn GraphTargetItem) -> bool {
    match (
        a.as_any().downcast_ref::<TypeItem>(),
        b.as_any().downcast_ref::<TypeItem>(),
    ) {
        (Some(left), Some(right)) => left.type_eq(right),
        _ => is_unbounded(a) && is_unbounded(b),
    }
}

/// Java `SetTypeIns.handleSetCoerce`.
#[must_use]
pub fn handle_set_coerce(
    value: Box<dyn GraphTargetItem>,
    type_item: Option<Box<dyn GraphTargetItem>>,
) -> Box<dyn GraphTargetItem> {
    let Some(type_item) = type_item else {
        return value;
    };
    let any = value.as_any();
    let is_convert_or_coerce = any.downcast_ref::<ConvertAvm2Item>().is_some()
        || any.downcast_ref::<CoerceAvm2Item>().is_some();
    if !is_convert_or_coerce {
        return value;
    }
    let convert_type = value.return_type();
    let Some(inner) = value.base().value.map(crate::graph::item_arena::clone_id) else {
        return value;
    };
    let inside_convert_type = inner.return_type();
    if type_equals(
        type_item.as_ref(),
        &**crate::graph::unit_arena::must_rc(convert_type),
    ) && is_unbounded(&**crate::graph::unit_arena::must_rc(inside_convert_type))
        && !is_unbounded(type_item.as_ref())
    {
        return inner;
    }
    let is_int_or_uint = type_equals(type_item.as_ref(), &TypeItem::int())
        || type_equals(type_item.as_ref(), &TypeItem::uint());
    if is_int_or_uint
        && type_equals(
            &**crate::graph::unit_arena::must_rc(inside_convert_type),
            &TypeItem::number(),
        )
    {
        return inner;
    }
    value
}

/// Java `InstructionDefinition.getNumberType`.
#[must_use]
pub fn get_number_type(item: &dyn GraphTargetItem) -> Box<dyn GraphTargetItem> {
    let any = item.as_any();
    if let Some(convert) = any.downcast_ref::<ConvertAvm2Item>() {
        return crate::graph::item_arena::clone_id(convert.type_item);
    }
    if let Some(coerce) = any.downcast_ref::<CoerceAvm2Item>() {
        return crate::graph::item_arena::clone_id(coerce.type_obj);
    }
    Box::new(TypeItem::number())
}

/// Sets `result`'s wrapped value (Java
/// `result.value = ...` / `result.value.value = ...`).
fn set_result_value(
    result: &mut dyn GraphTargetItem,
    new_value: crate::graph::item_arena::ItemId,
    wrap_coerce: bool,
) {
    if !wrap_coerce {
        result.base_mut().value = Some(new_value);
        return;
    }
    if let Some(inner_id) = result.base_mut().value_mut() {
        crate::graph::item_arena::with_item_mut(inner_id, |item| {
            item.base_mut().value = Some(new_value);
        });
    }
}

/// Java `SetTypeIns.handleResult` (reachable prefix;
/// see module doc).
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::implicit_hasher,
    clippy::needless_pass_by_value,
    reason = "mirrors the Java handleResult parameter list and shared-reference value/result handling"
)]
pub fn handle_result(
    value: Rc<dyn GraphTargetItem>,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
    local_reg_types: &crate::graph::fast_hasher::FastHashMap<i32, Box<dyn GraphTargetItem>>,
    line_start: Option<Rc<Avm2Instruction>>,
    result: Box<dyn GraphTargetItem>,
    reg_id: i32,
    _type_item: Box<dyn GraphTargetItem>,
) {
    let is_coerce_or_convert = value.as_any().downcast_ref::<CoerceAvm2Item>().is_some()
        || value.as_any().downcast_ref::<ConvertAvm2Item>().is_some();
    // Java shares the operand reference; keep the `Rc`.
    let not_coerced_value: Rc<dyn GraphTargetItem> = if is_coerce_or_convert {
        value.base().value.map_or_else(
            || value.clone(),
            |id| std::rc::Rc::from(crate::graph::item_arena::clone_id(id)),
        )
    } else {
        value.clone()
    };
    let mut result = result;

    stack.move_to_stack(output);
    if !stack.is_empty() {
        let peek_matches = stack
            .peek_rc()
            .map(|item| item.clone_box())
            .is_some_and(|peek| {
                crate::graph::graph_target_item::helpers::check_dup2(
                    not_coerced_value.as_ref(),
                    peek.as_ref(),
                    output,
                    stack,
                ) >= -1
            });
        if peek_matches {
            let new_value = crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(not_coerced_value.get_through_duplicate(
                    crate::graph::item_arena::alloc_current(not_coerced_value.clone_box()),
                )),
            );
            set_result_value(&mut *result, new_value, is_coerce_or_convert);

            if must_stay_intact2(&**crate::graph::unit_arena::must_rc(new_value))
                && let Some(set_local) = result.as_any().downcast_ref::<SetLocalAvm2Item>()
            {
                let set_local = set_local.clone();
                stack.pop();
                stack.move_to_stack(output);
                stack.add_to_output(result);
                stack.push(crate::graph::item_arena::alloc_current(Box::new(
                    LocalRegAvm2Item::new_rc(
                        None,
                        None,
                        set_local.reg_index,
                        set_local
                            .base()
                            .value
                            .and_then(crate::graph::item_arena::item_rc)
                            .map(|rc| std::rc::Rc::from(rc.clone_box())),
                        set_local
                            .type_item
                            .as_ref()
                            .map(|item| crate::graph::item_arena::clone_id(*item))
                            .map(crate::graph::item_arena::alloc_current),
                    ),
                )));
                return;
            }

            stack.pop();
            stack.move_to_stack(output);
            stack.push(crate::graph::item_arena::alloc_current(result));
            return;
        }

        if let Some(dup) = not_coerced_value.as_any().downcast_ref::<DuplicateItem>() {
            let inside_dup: Rc<dyn GraphTargetItem> = dup.base().value.map_or_else(
                || not_coerced_value.clone(),
                |id| std::rc::Rc::from(crate::graph::item_arena::clone_id(id)),
            );
            let intact = must_stay_intact1(
                &**crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(
                    inside_dup.as_ref(),
                ),
            );
            let peek_same = stack.peek_rc().is_some_and(|peek| {
                objects_value_equals(
                    &**crate::graph::unit_arena::must_rc(peek.get_through_duplicate(
                        crate::graph::item_arena::alloc_current(peek.clone_box()),
                    )),
                    &**crate::graph::unit_arena::must_rc(inside_dup.get_through_duplicate(
                        crate::graph::item_arena::alloc_current(inside_dup.clone_box()),
                    )),
                )
            });
            if !intact
                && peek_same
                && inside_dup
                    .as_any()
                    .downcast_ref::<DuplicateItem>()
                    .is_some()
                && reg_id > -1
            {
                stack.pop();
                let mut num_dups = 1;
                let mut current = inside_dup;
                while current.as_any().downcast_ref::<DuplicateItem>().is_some()
                    && !stack.is_empty()
                    && stack.peek_rc().is_some_and(|peek| {
                        objects_value_equals(
                            &**crate::graph::unit_arena::must_rc(peek.get_through_duplicate(
                                crate::graph::item_arena::alloc_current(peek.clone_box()),
                            )),
                            &**crate::graph::unit_arena::must_rc(current.get_through_duplicate(
                                crate::graph::item_arena::alloc_current(current.clone_box()),
                            )),
                        )
                    })
                {
                    current = current.base().value.map_or_else(
                        || current.clone(),
                        |id| std::rc::Rc::from(crate::graph::item_arena::clone_id(id)),
                    );
                    stack.pop();
                    num_dups += 1;
                }
                if is_coerce_or_convert {
                    set_result_value(
                        &mut *result,
                        crate::graph::item_arena::alloc_current(current.clone_box()),
                        true,
                    );
                } else {
                    result.base_mut().value =
                        Some(crate::graph::item_arena::alloc_current(current.clone_box()));
                }
                if output.last().is_some_and(|id| {
                    crate::graph::item_arena::current_arena().is_some_and(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<crate::graph::model::set_temporary_item::SetTemporaryItem>()
                            .is_some()
                    })
                }) {
                    output.pop();
                }
                stack.add_to_output(result);
                for _ in 0..num_dups {
                    let reg_type = local_reg_types.get(&reg_id).map_or_else(
                        || current.return_type(),
                        |t| crate::graph::item_arena::alloc_current(t.clone_box()),
                    );
                    stack.push(crate::graph::item_arena::alloc_current(Box::new(
                        LocalRegAvm2Item::new_rc(
                            None,
                            line_start.clone(),
                            reg_id,
                            Some(current.clone()),
                            Some(crate::graph::item_arena::alloc_current(
                                crate::graph::item_arena::clone_id(reg_type),
                            )),
                        ),
                    )));
                }
                return;
            }
        }
    }

    stack.finish_block(output);
    stack.add_to_output(result);
}
