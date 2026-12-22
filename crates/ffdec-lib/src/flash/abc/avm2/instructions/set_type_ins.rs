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
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::graph_target_item::helpers::check_dup2;
use crate::graph::graph_target_item::helpers::not_coerced_no_dup_id;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::item_arena::with_item_mut;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::must_rc;

/// Whether `item` is the unbounded type (Java
/// `TypeItem.UNBOUNDED` equals).
fn is_unbounded(item: ItemId) -> bool {
    with_item(item, |item| {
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

fn type_equals(a: ItemId, b: ItemId) -> bool {
    with_item(a, |a| {
        with_item(b, |b| type_equals_inner(a, b)).unwrap_or_default()
    })
    .unwrap_or_default()
}

/// Java `SetTypeIns.handleSetCoerce`.
#[must_use]
pub fn handle_set_coerce(value: ItemId, type_item: Option<ItemId>) -> ItemId {
    let Some(type_item) = type_item else {
        return value;
    };
    let value_rc = must_rc(value);
    let type_rc = must_rc(type_item);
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
    let inside_convert_type = must_with_item(inner, |item| item.return_type(inner));
    if type_equals(type_item, convert_type)
        && is_unbounded(inside_convert_type)
        && !is_unbounded(type_item)
    {
        return inner;
    }
    let is_int_or_uint = type_equals_inner(&**type_rc, &TypeItem::int())
        || type_equals_inner(&**type_rc, &TypeItem::uint());
    if is_int_or_uint && type_equals_inner(&**must_rc(inside_convert_type), &TypeItem::number()) {
        return inner;
    }
    value
}

/// Java `InstructionDefinition.getNumberType`.
#[must_use]
pub fn get_number_type(item: ItemId) -> ItemId {
    let rc = must_rc(item);
    let any = rc.as_any();
    if let Some(convert) = any.downcast_ref::<ConvertAvm2Item>() {
        return convert.type_item;
    }
    if let Some(coerce) = any.downcast_ref::<CoerceAvm2Item>() {
        return coerce.type_obj;
    }
    alloc_current(Box::new(TypeItem::number()))
}

/// Sets `result`'s wrapped value (Java
/// `result.value = ...` / `result.value.value = ...`).
fn set_result_value(result: ItemId, new_value: ItemId, wrap_coerce: bool) {
    if !wrap_coerce {
        with_item_mut(result, |item| {
            item.base_mut().value = Some(new_value);
        });
        return;
    }
    let inner_id = with_item_mut(result, |item| item.base_mut().value_mut()).flatten();
    if let Some(inner_id) = inner_id {
        with_item_mut(inner_id, |item| {
            item.base_mut().value = Some(new_value);
        });
    }
}

/// Arguments for [`handle_result`].
pub struct HandleResultArgs<'a1, 'a2, 'a3, 'a4, S> {
    pub value: ItemId,
    pub stack: &'a1 mut TranslateStack,
    pub output: &'a2 mut Vec<ItemId>,
    pub local_reg_types: &'a3 FastHashMap<i32, ItemId, S>,
    pub line_start: Option<&'a4 Rc<Avm2Instruction>>,
    pub result: ItemId,
    pub reg_id: i32,
    pub type_item: ItemId,
}

/// Java `SetTypeIns.handleResult` (reachable prefix;
/// see module doc).
pub fn handle_result<S: std::hash::BuildHasher>(args: HandleResultArgs<'_, '_, '_, '_, S>) {
    let HandleResultArgs {
        value,
        stack,
        output,
        local_reg_types,
        line_start,
        result,
        reg_id,
        type_item: _type_item,
    } = args;
    let (not_coerced_value, is_coerce_or_convert) = not_coerced_of(value);
    let mut walk = ResultWalk {
        stack,
        output,
        local_reg_types,
        line_start,
        not_coerced_value,
        is_coerce_or_convert,
        result,
        reg_id,
    };
    walk.stack.move_to_stack(walk.output);
    if !walk.stack.is_empty() {
        if walk.peek_match() {
            return;
        }
        if walk.dup_match() {
            return;
        }
    }
    walk.stack.finish_block(walk.output);
    walk.stack.add_to_output(walk.result);
}

/// Not-coerced value and coerce/convert flag of a result value.
fn not_coerced_of(value: ItemId) -> (ItemId, bool) {
    let value_rc = must_rc(value);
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

    (not_coerced_value, is_coerce_or_convert)
}

/// Shared state of the handle-result phases.
struct ResultWalk<'a1, 'a2, 'a3, 'a4, S: std::hash::BuildHasher> {
    stack: &'a1 mut TranslateStack,
    output: &'a2 mut Vec<ItemId>,
    local_reg_types: &'a3 FastHashMap<i32, ItemId, S>,
    line_start: Option<&'a4 Rc<Avm2Instruction>>,
    not_coerced_value: ItemId,
    is_coerce_or_convert: bool,
    result: ItemId,
    reg_id: i32,
}

impl<S: std::hash::BuildHasher> ResultWalk<'_, '_, '_, '_, S> {
    /// Peek-match phase; `true` when handled.
    fn peek_match(&mut self) -> bool {
        let peek_id = self.stack.peek_id();
        let peek_matches = peek_id.is_some_and(|pid| {
            // Java checks the dup against a clone of the
            // peeked item: `check_dup2`'s identity early-out
            // must not fire for the shared self.stack slot
            // (baseline `peek.clone_box()` allocation).
            let pid = alloc_current(clone_id(pid));
            check_dup2(self.not_coerced_value, pid, self.output, self.stack) >= -1
        });
        if peek_matches {
            let new_value = must_with_item(self.not_coerced_value, |item| {
                item.get_through_duplicate(self.not_coerced_value)
            });
            set_result_value(self.result, new_value, self.is_coerce_or_convert);

            let result_rc = must_rc(self.result);
            if must_stay_intact2(new_value)
                && let Some(set_local) = result_rc.as_any().downcast_ref::<SetLocalAvm2Item>()
            {
                self.stack.pop();
                self.stack.move_to_stack(self.output);
                self.stack.add_to_output(self.result);
                self.stack
                    .push(alloc_current(Box::new(LocalRegAvm2Item::new_rc(
                        None,
                        None,
                        set_local.reg_index,
                        set_local.base().value,
                        set_local.type_item,
                    ))));
                return true;
            }

            self.stack.pop();
            self.stack.move_to_stack(self.output);
            self.stack.push(self.result);
            return true;
        }

        false
    }

    /// Duplicate-match phase; `true` when handled.
    fn dup_match(&mut self) -> bool {
        let not_coerced_rc = must_rc(self.not_coerced_value);
        if let Some(dup) = not_coerced_rc.as_any().downcast_ref::<DuplicateItem>() {
            let inside_dup: ItemId = dup.base().value.unwrap_or(self.not_coerced_value);
            let inside_dup_rc = must_rc(inside_dup);
            let intact = must_stay_intact1(not_coerced_no_dup_id(inside_dup));
            let peek_same = self
                .stack
                .with_peek(|peek_id| {
                    must_with_item(peek_id, |peek| {
                        let peek_through = peek.get_through_duplicate(peek_id);
                        let inside_through = must_with_item(inside_dup, |item| {
                            item.get_through_duplicate(inside_dup)
                        });
                        objects_value_equals(peek_through, inside_through)
                    })
                })
                .unwrap_or_default();
            if !intact
                && peek_same
                && inside_dup_rc
                    .as_any()
                    .downcast_ref::<DuplicateItem>()
                    .is_some()
                && self.reg_id > -1
            {
                self.stack.pop();
                let mut num_dups = 1;
                let mut current = inside_dup;
                while with_item(current, |item| {
                    item.as_any().downcast_ref::<DuplicateItem>().is_some()
                })
                .unwrap_or_default()
                    && !self.stack.is_empty()
                    && self
                        .stack
                        .with_peek(|peek_id| {
                            must_with_item(peek_id, |peek| {
                                let peek_through = peek.get_through_duplicate(peek_id);
                                let current_through = must_with_item(current, |item| {
                                    item.get_through_duplicate(current)
                                });
                                objects_value_equals(peek_through, current_through)
                            })
                        })
                        .unwrap_or_default()
                {
                    current = with_item(current, |item| item.base().value)
                        .flatten()
                        .unwrap_or(current);
                    self.stack.pop();
                    num_dups += 1;
                }
                if self.is_coerce_or_convert {
                    set_result_value(self.result, current, true);
                } else {
                    with_item_mut(self.result, |item| {
                        item.base_mut().value = Some(current);
                    });
                }
                if self.output.last().is_some_and(|id| {
                    current_arena().is_some_and(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetTemporaryItem>()
                            .is_some()
                    })
                }) {
                    self.output.pop();
                }
                self.stack.add_to_output(self.result);
                for _ in 0..num_dups {
                    let reg_type = self
                        .local_reg_types
                        .get(&self.reg_id)
                        .copied()
                        .unwrap_or_else(|| {
                            must_with_item(current, |item| item.return_type(current))
                        });
                    self.stack
                        .push(alloc_current(Box::new(LocalRegAvm2Item::new_rc(
                            None,
                            self.line_start.cloned(),
                            self.reg_id,
                            Some(current),
                            Some(reg_type),
                        ))));
                }
                return true;
            }
        }
        false
    }
}
