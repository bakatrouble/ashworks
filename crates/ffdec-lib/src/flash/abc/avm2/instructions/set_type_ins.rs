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
fn is_unbounded(item: crate::graph::item_arena::ItemId) -> bool {
    crate::graph::item_arena::with_item(item, |item| {
        item.as_any().downcast_ref::<UnboundedTypeItem>().is_some()
    })
    .unwrap_or_default()
}

/// Whether two type items are equal (Java
/// `GraphTargetItem.equals` on type items).
fn type_equals_inner<A: GraphTargetItem + ?Sized, B: GraphTargetItem + ?Sized>(
    a: &A,
    b: &B,
) -> bool {
    match (
        a.as_any().downcast_ref::<TypeItem>(),
        b.as_any().downcast_ref::<TypeItem>(),
    ) {
        (Some(left), Some(right)) => left.type_eq(right),
        _ => {
            a.as_any().downcast_ref::<UnboundedTypeItem>().is_some()
                && b.as_any().downcast_ref::<UnboundedTypeItem>().is_some()
        }
    }
}

fn type_equals(a: crate::graph::item_arena::ItemId, b: crate::graph::item_arena::ItemId) -> bool {
    crate::graph::item_arena::with_item(a, |a| {
        crate::graph::item_arena::with_item(b, |b| type_equals_inner(a, b)).unwrap_or_default()
    })
    .unwrap_or_default()
}

/// Java `SetTypeIns.handleSetCoerce`.
#[must_use]
#[expect(clippy::expect_used, reason = "unit arena installed by callers")]
pub fn handle_set_coerce(
    value: crate::graph::item_arena::ItemId,
    type_item: Option<crate::graph::item_arena::ItemId>,
) -> crate::graph::item_arena::ItemId {
    let Some(type_item) = type_item else {
        return value;
    };
    let value_rc = crate::graph::unit_arena::must_rc(value);
    let type_rc = crate::graph::unit_arena::must_rc(type_item);
    let any = value_rc.as_any();
    let is_convert_or_coerce = any.downcast_ref::<ConvertAvm2Item>().is_some()
        || any.downcast_ref::<CoerceAvm2Item>().is_some();
    if !is_convert_or_coerce {
        return value;
    }
    let convert_type = value_rc.return_type(value);
    let Some(inner) = value_rc.base().value else {
        return value;
    };
    let inside_convert_type =
        crate::graph::item_arena::with_item(inner, |item| item.return_type(inner))
            .expect("unit arena installed");
    if type_equals(type_item, convert_type)
        && is_unbounded(inside_convert_type)
        && !is_unbounded(type_item)
    {
        return inner;
    }
    let is_int_or_uint = type_equals_inner(&**type_rc, &TypeItem::int())
        || type_equals_inner(&**type_rc, &TypeItem::uint());
    if is_int_or_uint
        && type_equals_inner(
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
pub fn get_number_type(item: crate::graph::item_arena::ItemId) -> crate::graph::item_arena::ItemId {
    let rc = crate::graph::unit_arena::must_rc(item);
    let any = rc.as_any();
    if let Some(convert) = any.downcast_ref::<ConvertAvm2Item>() {
        return convert.type_item;
    }
    if let Some(coerce) = any.downcast_ref::<CoerceAvm2Item>() {
        return coerce.type_obj;
    }
    crate::graph::item_arena::alloc_current(Box::new(TypeItem::number()))
}

/// Sets `result`'s wrapped value (Java
/// `result.value = ...` / `result.value.value = ...`).
fn set_result_value(
    result: crate::graph::item_arena::ItemId,
    new_value: crate::graph::item_arena::ItemId,
    wrap_coerce: bool,
) {
    if !wrap_coerce {
        crate::graph::item_arena::with_item_mut(result, |item| {
            item.base_mut().value = Some(new_value);
        });
        return;
    }
    let inner_id =
        crate::graph::item_arena::with_item_mut(result, |item| item.base_mut().value_mut())
            .flatten();
    if let Some(inner_id) = inner_id {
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
    clippy::expect_used,
    reason = "mirrors the Java handleResult parameter list and shared-reference value/result handling; unit arena installed by translate entry points"
)]
pub fn handle_result(
    value: ItemId,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
    local_reg_types: &crate::graph::fast_hasher::FastHashMap<i32, crate::graph::item_arena::ItemId>,
    line_start: Option<Rc<Avm2Instruction>>,
    result: ItemId,
    reg_id: i32,
    _type_item: ItemId,
) {
    let value_rc = crate::graph::unit_arena::must_rc(value);
    let is_coerce_or_convert = value_rc.as_any().downcast_ref::<CoerceAvm2Item>().is_some()
        || value_rc
            .as_any()
            .downcast_ref::<ConvertAvm2Item>()
            .is_some();
    // Java shares the operand reference.
    let not_coerced_value: ItemId = if is_coerce_or_convert {
        value_rc.base().value.unwrap_or(value)
    } else {
        value
    };
    let not_coerced_rc = crate::graph::unit_arena::must_rc(not_coerced_value);

    stack.move_to_stack(output);
    if !stack.is_empty() {
        let peek_id = stack.peek_id();
        let peek_matches = peek_id.is_some_and(|pid| {
            // Java checks the dup against a clone of the
            // peeked item: `check_dup2`'s identity early-out
            // must not fire for the shared stack slot
            // (baseline `peek.clone_box()` allocation).
            let pid =
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(pid));
            crate::graph::graph_target_item::helpers::check_dup2(
                not_coerced_value,
                pid,
                output,
                stack,
            ) >= -1
        });
        if peek_matches {
            let new_value = crate::graph::item_arena::with_item(not_coerced_value, |item| {
                item.get_through_duplicate(not_coerced_value)
            })
            .expect("unit arena installed");
            set_result_value(result, new_value, is_coerce_or_convert);

            let result_rc = crate::graph::unit_arena::must_rc(result);
            if must_stay_intact2(new_value)
                && let Some(set_local) = result_rc.as_any().downcast_ref::<SetLocalAvm2Item>()
            {
                stack.pop();
                stack.move_to_stack(output);
                stack.add_to_output(result);
                stack.push(crate::graph::item_arena::alloc_current(Box::new(
                    LocalRegAvm2Item::new_rc(
                        None,
                        None,
                        set_local.reg_index,
                        set_local.base().value,
                        set_local.type_item,
                    ),
                )));
                return;
            }

            stack.pop();
            stack.move_to_stack(output);
            stack.push(result);
            return;
        }

        if let Some(dup) = not_coerced_rc.as_any().downcast_ref::<DuplicateItem>() {
            let inside_dup: ItemId = dup.base().value.unwrap_or(not_coerced_value);
            let inside_dup_rc = crate::graph::unit_arena::must_rc(inside_dup);
            let intact = must_stay_intact1(
                crate::graph::graph_target_item::helpers::not_coerced_no_dup_id(inside_dup),
            );
            let peek_same = stack
                .with_peek(|peek_id| {
                    crate::graph::item_arena::with_item(peek_id, |peek| {
                        let peek_through = peek.get_through_duplicate(peek_id);
                        let inside_through =
                            crate::graph::item_arena::with_item(inside_dup, |item| {
                                item.get_through_duplicate(inside_dup)
                            })
                            .expect("unit arena installed");
                        objects_value_equals(peek_through, inside_through)
                    })
                    .expect("unit arena installed")
                })
                .unwrap_or_default();
            if !intact
                && peek_same
                && inside_dup_rc
                    .as_any()
                    .downcast_ref::<DuplicateItem>()
                    .is_some()
                && reg_id > -1
            {
                stack.pop();
                let mut num_dups = 1;
                let mut current = inside_dup;
                while crate::graph::item_arena::with_item(current, |item| {
                    item.as_any().downcast_ref::<DuplicateItem>().is_some()
                })
                .unwrap_or_default()
                    && !stack.is_empty()
                    && stack
                        .with_peek(|peek_id| {
                            crate::graph::item_arena::with_item(peek_id, |peek| {
                                let peek_through = peek.get_through_duplicate(peek_id);
                                let current_through =
                                    crate::graph::item_arena::with_item(current, |item| {
                                        item.get_through_duplicate(current)
                                    })
                                    .expect("unit arena installed");
                                objects_value_equals(peek_through, current_through)
                            })
                            .expect("unit arena installed")
                        })
                        .unwrap_or_default()
                {
                    current =
                        crate::graph::item_arena::with_item(current, |item| item.base().value)
                            .flatten()
                            .unwrap_or(current);
                    stack.pop();
                    num_dups += 1;
                }
                if is_coerce_or_convert {
                    set_result_value(result, current, true);
                } else {
                    crate::graph::item_arena::with_item_mut(result, |item| {
                        item.base_mut().value = Some(current);
                    });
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
                    let reg_type = local_reg_types.get(&reg_id).copied().unwrap_or_else(|| {
                        crate::graph::item_arena::with_item(current, |item| {
                            item.return_type(current)
                        })
                        .expect("unit arena installed")
                    });
                    stack.push(crate::graph::item_arena::alloc_current(Box::new(
                        LocalRegAvm2Item::new_rc(
                            None,
                            line_start.clone(),
                            reg_id,
                            Some(current),
                            Some(reg_type),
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
