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
use crate::flash::abc::avm2::instructions::set_type_ins::handle_result;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

use super::super::get_property_ins::resolve_property_type;
use super::folds::{fold_postfix_property_update, fold_prefix_property_update};
use super::handle_compound;
use super::handle_dup::{seg_dup_convert, seg_dup_direct};
use super::incdec_local::{LocalIncDec, try_local_reg_incdec};

pub(super) fn inc_dec(item: &dyn GraphTargetItem) -> Option<(bool, Box<dyn GraphTargetItem>)> {
    if let Some(inc) = item.as_any().downcast_ref::<IncrementAvm2Item>() {
        return inc
            .base()
            .value
            .map(|value| (true, crate::graph::item_arena::clone_id(value)));
    }
    if let Some(dec) = item.as_any().downcast_ref::<DecrementAvm2Item>() {
        return dec
            .base()
            .value
            .map(|value| (false, crate::graph::item_arena::clone_id(value)));
    }
    None
}

pub(super) fn typed_src_line(
    item: &dyn GraphTargetItem,
) -> (
    Option<std::rc::Rc<crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction>>,
    Option<std::rc::Rc<crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction>>,
) {
    if let Some(inc) = item.as_any().downcast_ref::<IncrementAvm2Item>() {
        return (inc.typed_instruction(), inc.typed_line_start());
    }
    if let Some(dec) = item.as_any().downcast_ref::<DecrementAvm2Item>() {
        return (dec.typed_instruction(), dec.typed_line_start());
    }
    (None, None)
}

pub(super) fn output_tail_set_temp(ctx: &InsTranslateCtx) -> Option<SetTemporaryItem> {
    {
        {
            {
                ctx.output.last().and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetTemporaryItem>()
                            .cloned()
                    })
                })
            }
        }
    }
}

/// Java `handleSetProperty` (InstructionDefinition).
#[expect(
    clippy::too_many_lines,
    reason = "faithful port of the Java handleSetProperty segment dispatch"
)]
pub(super) fn handle_set_property(ctx: &mut InsTranslateCtx, init: bool) {
    ctx.stack.allow_swap(ctx.output);
    let multiname_index = ctx.operand(0);
    let value = ctx.pop_required();
    let mut multiname = resolve_multiname_translate(ctx, true, multiname_index);
    let mut obj = ctx.pop_required();

    if !init
        && fold_prefix_property_update(
            ctx,
            &**crate::graph::unit_arena::must_rc(obj),
            &multiname,
            &**crate::graph::unit_arena::must_rc(value),
        )
    {
        return;
    }
    if !init
        && fold_postfix_property_update(
            ctx,
            &**crate::graph::unit_arena::must_rc(obj),
            &multiname,
            &**crate::graph::unit_arena::must_rc(value),
        )
    {
        return;
    }

    // (Upstream commented block lines 572-683 not
    // ported: dead code.)

    if seg_dup_direct(
        ctx,
        &**crate::graph::unit_arena::must_rc(value),
        &**crate::graph::unit_arena::must_rc(obj),
    ) {
        return;
    }
    if seg_dup_convert(
        ctx,
        &**crate::graph::unit_arena::must_rc(value),
        &**crate::graph::unit_arena::must_rc(obj),
    ) {
        return;
    }

    if let (Some(value_local), Some(obj_local)) = (
        crate::graph::unit_arena::must_rc(value)
            .as_any()
            .downcast_ref::<LocalRegAvm2Item>(),
        crate::graph::unit_arena::must_rc(obj)
            .as_any()
            .downcast_ref::<LocalRegAvm2Item>(),
    ) {
        let regs = LocalIncDec {
            value_reg: value_local.reg_index,
            name_reg: multiname.name.and_then(|name_id| {
                crate::graph::item_arena::with_item(name_id, |name| {
                    name.as_any()
                        .downcast_ref::<LocalRegAvm2Item>()
                        .map(|item| item.reg_index)
                })
                .unwrap_or_default()
            }),
            obj_reg: obj_local.reg_index,
        };
        if try_local_reg_incdec(ctx, &regs, &multiname) {
            return;
        }
    }

    if super::incdec_air::seg_9_with_result(
        ctx,
        &**crate::graph::unit_arena::must_rc(value),
        &multiname,
        multiname_index,
    ) {
        return;
    }
    if super::incdec_air::seg_9_no_result(
        ctx,
        &**crate::graph::unit_arena::must_rc(value),
        &multiname,
    ) {
        return;
    }
    if super::incdec_air::seg_10_with_result_air(
        ctx,
        &**crate::graph::unit_arena::must_rc(value),
        &multiname,
        multiname_index,
    ) {
        return;
    }
    if super::incdec_air::seg_10_no_result_air(
        ctx,
        &**crate::graph::unit_arena::must_rc(value),
        &multiname,
    ) {
        return;
    }

    comma_name_dedup(ctx, &mut multiname);

    if super::init_vector::init_vector_segment(
        ctx,
        &**crate::graph::unit_arena::must_rc(obj),
        &**crate::graph::unit_arena::must_rc(value),
    ) {
        return;
    }

    obj = crate::graph::item_arena::alloc_current(unwrap_temporary_find_property(
        ctx,
        crate::graph::item_arena::clone_id(obj),
    ));

    let resolution =
        resolve_property_type(ctx, &**crate::graph::unit_arena::must_rc(obj), &multiname);
    let mut result: Box<dyn GraphTargetItem> = if init {
        Box::new(InitPropertyAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(obj)),
            crate::graph::item_arena::alloc_current(Box::new(multiname.clone())),
            Some(crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(value),
            )),
            Some(crate::graph::item_arena::alloc_current(
                resolution.type_item.clone_box(),
            )),
            Some(crate::graph::item_arena::alloc_current(
                resolution.call_type.clone_box(),
            )),
            resolution.is_static,
        ))
    } else {
        Box::new(SetPropertyAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(obj)),
            crate::graph::item_arena::alloc_current(Box::new(multiname.clone())),
            Some(crate::graph::item_arena::alloc_current(
                crate::graph::item_arena::clone_id(value),
            )),
            Some(crate::graph::item_arena::alloc_current(
                resolution.type_item.clone_box(),
            )),
            Some(crate::graph::item_arena::alloc_current(
                resolution.call_type.clone_box(),
            )),
            resolution.is_static,
        ))
    };
    if let Some(set_prop) = result.as_any_mut().downcast_mut::<SetPropertyAvm2Item>() {
        handle_compound(
            ctx,
            &**crate::graph::unit_arena::must_rc(obj),
            &mut multiname,
            &**crate::graph::unit_arena::must_rc(value),
            set_prop
                as &mut dyn crate::flash::abc::avm2::model::set_type_avm2_item::SetTypeAvm2Item,
        );
    } else if let Some(init_prop) = result.as_any_mut().downcast_mut::<InitPropertyAvm2Item>() {
        handle_compound(
            ctx,
            &**crate::graph::unit_arena::must_rc(obj),
            &mut multiname,
            &**crate::graph::unit_arena::must_rc(value),
            init_prop
                as &mut dyn crate::flash::abc::avm2::model::set_type_avm2_item::SetTypeAvm2Item,
        );
    }

    handle_result(
        value,
        ctx.stack,
        ctx.output,
        ctx.local_reg_types,
        ctx.line_start_instruction.clone(),
        crate::graph::item_arena::alloc_current(result),
        -1,
        crate::graph::item_arena::alloc_current(resolution.type_item),
    );
}

/// Multiname-name Comma dedup (usage count 1).
fn comma_name_dedup(ctx: &mut InsTranslateCtx, multiname: &mut FullMultinameAvm2Item) {
    let Some(comma) = multiname.name.and_then(|__value_id| {
        crate::graph::item_arena::with_item(__value_id, |name| {
            name.as_any().downcast_ref::<CommaExpressionItem>().cloned()
        })
        .unwrap_or_default()
    }) else {
        return;
    };
    if comma.commands.len() != 2 {
        return;
    }
    let (Some(set_local), Some(local_reg)) = (
        crate::graph::unit_arena::must_rc(comma.commands[0])
            .as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .cloned(),
        crate::graph::unit_arena::must_rc(comma.commands[1])
            .as_any()
            .downcast_ref::<LocalRegAvm2Item>()
            .cloned(),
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
        multiname.name = set_local
            .base()
            .value
            .map(crate::graph::item_arena::clone_id)
            .map(crate::graph::item_arena::alloc_current);
    }
}
