// SPDX-License-Identifier: LGPL-3.0-or-later
//! `foldUnsignedLocalPostUpdate` + `hasUnsignedWrites`
//! split of `GetLocalTypeIns` (Java identity check
//! `saved.value != loaded.computedValue` ports as
//! structural value equality — the port clones items
//! where Java shares them).

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_LOCAL_REG_INDEX;
use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::type_item::TypeItem;

use super::super::set_local_type_ins::set_local_register_id;
use super::typed_src_of;

/// Whether a type item is `uint` (Java
/// `TypeItem.UINT.equals(...)`).
fn is_uint(item: &dyn GraphTargetItem) -> bool {
    item.as_any()
        .downcast_ref::<TypeItem>()
        .is_some_and(|type_item| type_item.type_eq(&TypeItem::uint()))
}

/// Setlocal usages at a position (Java
/// `AVM2LocalData.getSetLocalUsages`).
pub(crate) fn usages_of(
    ctx: &InsTranslateCtx,
    pos: i32,
) -> crate::graph::fast_hasher::FastHashSet<i32> {
    ctx.set_local_pos_to_get_local_pos
        .borrow()
        .get(&pos)
        .cloned()
        .unwrap_or_default()
}

/// Java `foldUnsignedLocalPostUpdate`.
#[expect(
    clippy::too_many_lines,
    clippy::expect_used,
    reason = "faithful port of the Java foldUnsignedLocalPostUpdate guard chain; unit arena installed by translate entry points"
)]
pub(super) fn fold_unsigned_local_post_update(
    ctx: &mut InsTranslateCtx,
    loaded: &LocalRegAvm2Item,
) -> bool {
    let Some(write) = ({
        {
            {
                ctx.output.last().and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetLocalAvm2Item>()
                            .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
                    })
                })
            }
        }
    }) else {
        return false;
    };
    if write.reg_index == loaded.reg_index {
        return false;
    }
    let Some(write_value_id) = write.get_value() else {
        return false;
    };
    let write_value = crate::graph::unit_arena::must_rc(write_value_id);
    if write_value
        .as_any()
        .downcast_ref::<ConvertAvm2Item>()
        .is_none()
        || !is_uint(&**crate::graph::unit_arena::must_rc(
            write_value.return_type(write_value_id),
        ))
    {
        return false;
    }
    let Some(update) = write_value
        .base()
        .value
        .and_then(crate::graph::item_arena::item_rc)
    else {
        return false;
    };
    let is_inc = update
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .is_some();
    let is_dec = update
        .as_any()
        .downcast_ref::<DecrementAvm2Item>()
        .is_some();
    if !is_inc && !is_dec {
        return false;
    }
    let Some(update_src) = typed_src_of(&**update) else {
        return false;
    };
    let opcode = update_src.definition.code;
    if opcode != avm2_instructions::Increment && opcode != avm2_instructions::Decrement {
        return false;
    }
    let Some(saved) = update
        .base()
        .value
        .and_then(crate::graph::item_arena::item_rc)
        .and_then(|rc| {
            rc.as_any().downcast_ref::<SetLocalAvm2Item>().map(
                crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy,
            )
        })
    else {
        return false;
    };
    let saved_clone = saved.arena_copy();
    let Some(saved_value) = saved_clone.get_value() else {
        return false;
    };
    let computed_matches = loaded
        .computed_value
        .as_ref()
        .is_some_and(|computed| objects_value_equals(*computed, saved_value));
    let saved_rc = crate::graph::unit_arena::must_rc(saved_value);
    if saved_clone.reg_index != loaded.reg_index
        || saved_clone.get_src().is_none()
        || !computed_matches
        || saved_rc
            .as_any()
            .downcast_ref::<ConvertAvm2Item>()
            .is_none()
        || !is_uint(&**crate::graph::unit_arena::must_rc(
            crate::graph::item_arena::with_item(saved_value, |item| item.return_type(saved_value))
                .expect("unit arena installed"),
        ))
    {
        return false;
    }
    let Some(original_id) =
        crate::graph::item_arena::with_item(saved_value, |item| item.base().value).flatten()
    else {
        return false;
    };
    let Some(original) = crate::graph::unit_arena::must_rc(original_id)
        .as_any()
        .downcast_ref::<LocalRegAvm2Item>()
        .map(crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item::arena_copy)
    else {
        return false;
    };
    let original_clone = original;
    if original_clone.reg_index != write.reg_index
        || !is_uint(&**crate::graph::unit_arena::must_rc(
            original_clone.return_type(original_id),
        ))
        || write.get_src().is_none()
    {
        return false;
    }
    let Some(code) = ctx.code.clone() else {
        return false;
    };
    let read_pos = code.adr2pos(ctx.ins.get_address());
    let Ok(read_pos) = read_pos else {
        return false;
    };
    let saved_src_addr = saved_clone
        .get_src()
        .map(|src| crate::graph::unit_arena::must_source_rc(src).get_address());
    let Some(saved_src_addr) = saved_src_addr else {
        return false;
    };
    let Ok(saved_ip) = code.adr2pos(saved_src_addr) else {
        return false;
    };
    let usages = usages_of(ctx, saved_ip);
    let write_src_addr = write
        .get_src()
        .map(|src| crate::graph::unit_arena::must_source_rc(src).get_address());
    let Some(write_src_addr) = write_src_addr else {
        return false;
    };
    let Ok(write_ip) = code.adr2pos(write_src_addr) else {
        return false;
    };
    if usages.len() != 1
        || !usages.contains(&read_pos)
        || write_ip + 1 != read_pos
        || !has_unsigned_writes(ctx, write.reg_index)
    {
        return false;
    }

    let update_line = update
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .map(crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_line_start)
            },
            |item| Some(item.typed_line_start()),
        )
        .flatten();
    ctx.output.pop();
    ctx.stack.move_to_stack(ctx.output);
    let original_box: Box<dyn GraphTargetItem> = Box::new(original_clone);
    if opcode == avm2_instructions::Increment {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PostIncrementAvm2Item::new(
                Some(update_src),
                update_line,
                crate::graph::item_arena::alloc_current(original_box),
                Some(crate::graph::item_arena::alloc_current(Box::new(
                    TypeItem::uint(),
                ))),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    } else {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PostDecrementAvm2Item::new(
                Some(update_src),
                update_line,
                crate::graph::item_arena::alloc_current(original_box),
                Some(crate::graph::item_arena::alloc_current(Box::new(
                    TypeItem::uint(),
                ))),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    }
    true
}

/// Java `hasUnsignedWrites`.
fn has_unsigned_writes(ctx: &InsTranslateCtx, reg_id: i32) -> bool {
    let Some(code) = &ctx.code else {
        return false;
    };
    let instructions = &code.code;
    for (index, instruction) in instructions.iter().enumerate() {
        let def_code = instruction.definition.code;
        if super::super::set_local_type_ins::is_set_local_type(def_code) {
            if set_local_register_id(instruction) == reg_id {
                let mut source = index.checked_sub(1);
                if source
                    .is_some_and(|src| instructions[src].definition.code == avm2_instructions::Dup)
                {
                    source = source.and_then(|src| src.checked_sub(1));
                }
                let Some(source) = source else {
                    return false;
                };
                if instructions[source].definition.code != avm2_instructions::ConvertU {
                    return false;
                }
            }
        } else if !super::is_get_local_type(def_code) {
            for (op, operand_type) in instruction.definition.operands.iter().enumerate() {
                let operand = instruction.operands.get(op).copied().unwrap_or(0);
                if *operand_type == DAT_LOCAL_REG_INDEX && operand == reg_id {
                    return false;
                }
            }
        }
    }
    true
}
