// SPDX-License-Identifier: LGPL-3.0-or-later
//! `handleSetProperty` entry and remaining segments
//! (InstructionDefinition.java lines 558-1411), split
//! for the line gate. Upstream blocks under `/* */`
//! comments (lines 572-683 and the checkIncDec calls
//! at 1142-1158) are dead code and not ported. Java
//! shared-item mutations port as cloned-item rewrites
//! and `==` identity as structural equality
//! (documented deviations, as elsewhere).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::unwrap_temporary_find_property;
use crate::flash::abc::avm2::instructions::ins_behavior::resolve_multiname_translate;
use crate::flash::abc::avm2::instructions::set_type_ins::HandleResultArgs;
use crate::flash::abc::avm2::instructions::set_type_ins::handle_result;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2ItemArgs;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2ItemArgs;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

use super::super::get_property_ins::resolve_property_type;
use super::folds::{fold_postfix_property_update, fold_prefix_property_update};
use super::handle_compound;
use super::handle_dup::{seg_dup_convert, seg_dup_direct};
use super::incdec_local::{LocalIncDec, try_local_reg_incdec};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

pub(super) fn inc_dec(item: ItemId) -> Option<(bool, ItemId)> {
    with_item(item, |item| {
        if let Some(inc) = item.as_any().downcast_ref::<IncrementAvm2Item>() {
            return inc.base().value.map(|value| (true, value));
        }
        if let Some(dec) = item.as_any().downcast_ref::<DecrementAvm2Item>() {
            return dec.base().value.map(|value| (false, value));
        }
        None
    })
    .flatten()
}

pub(super) fn typed_src_line(
    item: ItemId,
) -> (
    Option<std::rc::Rc<Avm2Instruction>>,
    Option<std::rc::Rc<Avm2Instruction>>,
) {
    with_item(item, |item| {
        if let Some(inc) = item.as_any().downcast_ref::<IncrementAvm2Item>() {
            return (inc.typed_instruction(), inc.typed_line_start());
        }
        if let Some(dec) = item.as_any().downcast_ref::<DecrementAvm2Item>() {
            return (dec.typed_instruction(), dec.typed_line_start());
        }
        (None, None)
    })
    .unwrap_or_default()
}

pub(super) fn output_tail_set_temp(ctx: &InsTranslateCtx) -> Option<SetTemporaryItem> {
    {
        {
            {
                ctx.output.last().and_then(|id| {
                    current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetTemporaryItem>()
                            .map(SetTemporaryItem::arena_copy)
                    })
                })
            }
        }
    }
}

/// Java `handleSetProperty` (InstructionDefinition).
pub(super) fn handle_set_property(ctx: &mut InsTranslateCtx, init: bool) {
    ctx.stack.allow_swap(ctx.output);
    let multiname_index = ctx.operand(0);
    let value = ctx.pop_required();
    let mut multiname = resolve_multiname_translate(ctx, true, multiname_index);
    let mut obj = ctx.pop_required();

    if !init && fold_prefix_property_update(ctx, obj, &multiname, value) {
        return;
    }
    if !init && fold_postfix_property_update(ctx, obj, &multiname, value) {
        return;
    }

    // (Upstream commented block lines 572-683 not
    // ported: dead code.)

    if seg_dup_direct(ctx, value, obj) {
        return;
    }
    if seg_dup_convert(ctx, value, obj) {
        return;
    }

    if let (Some(value_local), Some(obj_local)) = (
        must_rc(value).as_any().downcast_ref::<LocalRegAvm2Item>(),
        must_rc(obj).as_any().downcast_ref::<LocalRegAvm2Item>(),
    ) {
        let regs = LocalIncDec {
            value: value_local.reg_index,
            name: multiname.name.and_then(|name_id| {
                with_item(name_id, |name| {
                    name.as_any()
                        .downcast_ref::<LocalRegAvm2Item>()
                        .map(|item| item.reg_index)
                })
                .unwrap_or_default()
            }),
            obj: obj_local.reg_index,
        };
        if try_local_reg_incdec(ctx, &regs, &multiname) {
            return;
        }
    }

    if super::incdec_air::seg_9_with_result(ctx, value, &multiname, multiname_index) {
        return;
    }
    if super::incdec_air::seg_9_no_result(ctx, value, &multiname) {
        return;
    }
    if super::incdec_air::seg_10_with_result_air(ctx, value, &multiname, multiname_index) {
        return;
    }
    if super::incdec_air::seg_10_no_result_air(ctx, value, &multiname) {
        return;
    }

    comma_name_dedup(ctx, &mut multiname);

    if super::init_vector::init_vector_segment(ctx, obj, value) {
        return;
    }

    obj = unwrap_temporary_find_property(ctx, obj);

    let resolution = resolve_property_type(ctx, obj, &multiname);
    let result_id = if init {
        let mut item = InitPropertyAvm2Item::new(InitPropertyAvm2ItemArgs {
            instruction: Some(ctx.ins_rc()),
            line_start_ins: ctx.line_start_instruction.clone(),
            object: obj,
            property_name: alloc_current(Box::new(multiname.arena_copy())),
            value: Some(value),
            type_item: Some(resolution.type_item),
            call_type: Some(resolution.call_type),
            is_static: resolution.is_static,
        });
        handle_compound(ctx, obj, &mut multiname, value, &mut item);
        alloc_current(Box::new(item))
    } else {
        let mut item = SetPropertyAvm2Item::new(SetPropertyAvm2ItemArgs {
            instruction: Some(ctx.ins_rc()),
            line_start_ins: ctx.line_start_instruction.clone(),
            object: obj,
            property_name: alloc_current(Box::new(multiname.arena_copy())),
            value: Some(value),
            type_item: Some(resolution.type_item),
            call_type: Some(resolution.call_type),
            is_static: resolution.is_static,
        });
        handle_compound(ctx, obj, &mut multiname, value, &mut item);
        alloc_current(Box::new(item))
    };

    handle_result(HandleResultArgs {
        value,
        stack: ctx.stack,
        output: ctx.output,
        local_reg_types: ctx.local_reg_types,
        line_start: ctx.line_start_instruction.as_ref(),
        result: result_id,
        reg_id: -1,
        type_item: resolution.type_item,
    });
}

/// Multiname-name Comma dedup (usage count 1).
fn comma_name_dedup(ctx: &mut InsTranslateCtx, multiname: &mut FullMultinameAvm2Item) {
    let Some(comma) = multiname.name.and_then(|__value_id| {
        with_item(__value_id, |name| {
            name.as_any()
                .downcast_ref::<CommaExpressionItem>()
                .map(CommaExpressionItem::arena_copy)
        })
        .unwrap_or_default()
    }) else {
        return;
    };
    if comma.commands.len() != 2 {
        return;
    }
    let (Some(set_local), Some(local_reg)) = (
        must_rc(comma.commands[0])
            .as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .map(SetLocalAvm2Item::arena_copy),
        must_rc(comma.commands[1])
            .as_any()
            .downcast_ref::<LocalRegAvm2Item>()
            .map(LocalRegAvm2Item::arena_copy),
    ) else {
        return;
    };
    if set_local.reg_index != local_reg.reg_index {
        return;
    }
    let Some(src) = set_local.typed_instruction() else {
        return;
    };
    let Some(code) = ctx.code.clone() else {
        return;
    };
    let Ok(ip) = code.adr2pos(src.get_address()) else {
        return;
    };
    if super::super::super::localregs::get_local_type_ins::fold_unsigned::usages_of(ctx, ip).len()
        == 1
    {
        multiname.name = set_local.base().value;
    }
}
