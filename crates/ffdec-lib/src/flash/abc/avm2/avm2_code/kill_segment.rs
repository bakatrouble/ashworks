// SPDX-License-Identifier: LGPL-3.0-or-later
//! Kill-rewrite segments of `toSourceOutput`
//! (AVM2Code.java lines 1959-2030), split for the line
//! gate. Java `==` identity checks port as structural
//! equality (documented clone deviation, as
//! elsewhere).

use crate::flash::abc::avm2::convert_exception::ConvertException;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::instructions::set_type_ins::get_number_type;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::push_item::PushItem;

use super::Avm2Code;
use super::to_source_output::ToSourceParams;
use crate::graph::fast_hasher::FastHashSet;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::graph::item_arena::ItemId;

/// Outcome of the Kill segment (Java `continue` sites).
pub(super) enum KillAction {
    /// No rewrite matched; translate Kill normally.
    None,
    /// Rewritten; Java does `ip++; continue`.
    HandledSkip1,
    /// Rewritten; Java does `ip += 2; continue`.
    HandledSkip2,
}

/// Java Kill handling inside `toSourceOutput`.
pub(super) fn kill_action(
    code: &Avm2Code,
    params: &mut ToSourceParams<'_>,
    ip: usize,
) -> Result<KillAction, ConvertException> {
    let killed_reg = code.code[ip].operands.first().copied().unwrap_or(0);

    // i++ of a slot through a temporary register:
    // getglobalscope, getslot N, increment, setlocal R,
    // getlocal R, getglobalscope, swap, setslot N, kill R
    let output_len = params.output.len();
    let (saved_set_local, result_on_stack, saved_is_set_local) =
        kill_saved_set_local(params, output_len);

    if output_len >= 2
        && let Some(set_slot) = current_arena().and_then(|arena| {
            arena
                .borrow()
                .get(params.output[output_len - 1])
                .as_any()
                .downcast_ref::<SetSlotAvm2Item>()
                .map(SetSlotAvm2Item::arena_copy)
        })
        && let Some(set_loc) = &saved_set_local
        && (saved_is_set_local || result_on_stack)
    {
        let usages: Option<FastHashSet<i32>> = {
            let src = set_loc.typed_instruction();
            match src {
                Some(src) => {
                    let pos = code.adr2pos(src.get_address())?;
                    params
                        .set_local_pos_to_get_local_pos
                        .borrow()
                        .get(&pos)
                        .cloned()
                }
                None => None,
            }
        };
        let value_is_killed_reg = set_slot.base().value.is_some_and(|__value_id| {
            with_item(__value_id, |value| {
                value
                    .as_any()
                    .downcast_ref::<LocalRegAvm2Item>()
                    .is_some_and(|local| local.reg_index == killed_reg)
            })
            .unwrap_or(false)
        });
        if set_loc.reg_index == killed_reg
            && value_is_killed_reg
            && (!result_on_stack
                || (params.stack.is_empty()
                    && usages.as_ref().is_some_and(|usages| usages.len() == 1)))
            && let Some(value) = set_loc.base().value
        {
            let not_coerced = must_with_item(value, |item| item.get_not_coerced(value));
            let increment = must_rc(not_coerced)
                .as_any()
                .downcast_ref::<IncrementAvm2Item>()
                .is_some();
            let decrement = must_rc(not_coerced)
                .as_any()
                .downcast_ref::<DecrementAvm2Item>()
                .is_some();
            let inside = if increment || decrement {
                with_item(not_coerced, |item| item.base().value)
                    .unwrap_or_default()
                    .and_then(|__value_id| {
                        with_item(__value_id, |item| item.get_not_coerced(__value_id))
                    })
            } else {
                None
            };
            if let Some(inside) = inside
                && let Some(get_slot) = must_rc(inside).as_any().downcast_ref::<GetSlotAvm2Item>()
                && get_slot.slot_index == set_slot.slot_index
                && !with_item(set_slot.scope, |item| item.has_side_effect()).unwrap_or_default()
                && objects_value_equals(
                    with_item(get_slot.scope, |item| {
                        item.get_through_register(get_slot.scope)
                    })
                    .unwrap_or(get_slot.scope),
                    with_item(set_slot.scope, |item| {
                        item.get_through_register(set_slot.scope)
                    })
                    .unwrap_or(set_slot.scope),
                )
            {
                let type_item = get_number_type(value);
                return Ok(push_slot_inc_dec(
                    params,
                    result_on_stack,
                    increment,
                    set_slot.typed_instruction(),
                    set_slot.typed_line_start(),
                    inside,
                    type_item,
                ));
            }
        }
    }

    // SetProperty result-through-temporary rewrite.
    Ok(kill_set_property_rewrite(
        code, params, ip, killed_reg, output_len,
    ))
}

/// SetProperty result-through-temporary rewrite of
/// [`kill_action`].
fn kill_set_property_rewrite(
    code: &Avm2Code,
    params: &mut ToSourceParams<'_>,
    ip: usize,
    killed_reg: i32,
    output_len: usize,
) -> KillAction {
    let tail_is_set_prop = output_len >= 2
        && current_arena().is_some_and(|arena| {
            arena
                .borrow()
                .get(params.output[output_len - 1])
                .as_any()
                .downcast_ref::<SetPropertyAvm2Item>()
                .is_some()
        });
    let tail2_is_set_local_killed = output_len >= 2
        && current_arena().is_some_and(|arena| {
            arena
                .borrow()
                .get(params.output[output_len - 2])
                .as_any()
                .downcast_ref::<SetLocalAvm2Item>()
                .is_some_and(|set_local| set_local.reg_index == killed_reg)
        });
    if output_len >= 2
        && !params.stack.is_empty()
        && params
            .stack
            .peek_rc()
            .as_ref()
            .and_then(|peek| peek.as_any().downcast_ref::<LocalRegAvm2Item>())
            .is_some_and(|local| local.reg_index == killed_reg)
        && tail_is_set_prop
        && tail2_is_set_local_killed
    {
        let Some(arena) = current_arena() else {
            return KillAction::None;
        };
        let set_loc_opt = {
            let arena = arena.borrow();
            arena
                .get(params.output[output_len - 2])
                .as_any()
                .downcast_ref::<SetLocalAvm2Item>()
                .map(SetLocalAvm2Item::arena_copy)
        };
        let Some(set_loc) = set_loc_opt else {
            return KillAction::None;
        };
        let ins_after = code.code.get(ip + 1);
        let set_prop_matches = {
            let mut arena = arena.borrow_mut();
            arena
                .get_mut(params.output[output_len - 1])
                .as_any_mut()
                .downcast_mut::<SetPropertyAvm2Item>()
                .is_some_and(|set_prop| {
                    set_prop.base().value.is_some_and(|__value_id| {
                        with_item(__value_id, |value| {
                            value
                                .as_any()
                                .downcast_ref::<LocalRegAvm2Item>()
                                .is_some_and(|local| local.reg_index == killed_reg)
                        })
                        .unwrap_or(false)
                    })
                })
        };
        if ins_after.is_some_and(|next| next.definition.code == avm2_instructions::Pop)
            && set_prop_matches
        {
            let mut arena = arena.borrow_mut();
            if let Some(set_prop) = arena
                .get_mut(params.output[output_len - 1])
                .as_any_mut()
                .downcast_mut::<SetPropertyAvm2Item>()
            {
                set_prop.base_mut().value.clone_from(&set_loc.base().value);
            }
            params.output.remove(output_len - 2);
            params.stack.pop();
            return KillAction::HandledSkip2;
        }
    }

    KillAction::None
}

/// Saved set-local probe of [`kill_action`]: the
/// set-local under the output tail, whether the
/// result is already on the stack, and whether the
/// saved item itself is a set-local.
fn kill_saved_set_local(
    params: &ToSourceParams<'_>,
    output_len: usize,
) -> (Option<SetLocalAvm2Item>, bool, bool) {
    let saved = if output_len >= 2 {
        current_arena().map(|arena| {
            arena
                .borrow_mut()
                .take_or_clone(params.output[output_len - 2])
        })
    } else {
        None
    };
    let saved_set_local_value = saved.as_ref().and_then(|saved| {
        saved
            .as_any()
            .downcast_ref::<PushItem>()
            .and_then(|push| push.base().value.map(clone_id))
            .and_then(|value| {
                value
                    .as_any()
                    .downcast_ref::<SetLocalAvm2Item>()
                    .map(SetLocalAvm2Item::arena_copy)
            })
    });
    let result_on_stack = saved_set_local_value.is_some();
    let saved_is_set_local = saved
        .as_ref()
        .is_some_and(|s| s.as_any().downcast_ref::<SetLocalAvm2Item>().is_some());
    let saved_set_local = saved
        .as_ref()
        .and_then(|saved| saved.as_any().downcast_ref::<SetLocalAvm2Item>())
        .map(SetLocalAvm2Item::arena_copy)
        .or_else(|| {
            saved_set_local_value
                .as_ref()
                .map(SetLocalAvm2Item::arena_copy)
        });
    (saved_set_local, result_on_stack, saved_is_set_local)
}

/// Push phase of the slot inc/dec rewrite in
/// [`kill_action`].
fn push_slot_inc_dec(
    params: &mut ToSourceParams<'_>,
    result_on_stack: bool,
    increment: bool,
    src: Option<Rc<Avm2Instruction>>,
    line: Option<Rc<Avm2Instruction>>,
    inside: ItemId,
    type_item: ItemId,
) -> KillAction {
    params.output.pop();
    params.output.pop();
    if result_on_stack {
        // dup before setlocal keeps the
        // updated value: ++slot / --slot.
        params.stack.move_to_stack(params.output);
        if increment {
            params
                .stack
                .push(alloc_current(Box::new(PreIncrementAvm2Item::new(
                    src,
                    line,
                    inside,
                    Some(type_item),
                ))));
        } else {
            params
                .stack
                .push(alloc_current(Box::new(PreDecrementAvm2Item::new(
                    src,
                    line,
                    inside,
                    Some(type_item),
                ))));
        }
    } else if increment {
        {
            params
                .output
                .push(alloc_current(Box::new(PostIncrementAvm2Item::new(
                    src,
                    line,
                    inside,
                    Some(type_item),
                ))));
        };
    } else {
        {
            params
                .output
                .push(alloc_current(Box::new(PostDecrementAvm2Item::new(
                    src,
                    line,
                    inside,
                    Some(type_item),
                ))));
        };
    }
    KillAction::HandledSkip1
}
