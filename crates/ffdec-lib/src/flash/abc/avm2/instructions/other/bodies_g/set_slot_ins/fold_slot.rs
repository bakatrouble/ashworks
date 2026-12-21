// SPDX-License-Identifier: LGPL-3.0-or-later
//! Fold helpers of `SetSlotIns` (split for the <400-line layout limit).

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::instructions::set_type_ins::get_number_type;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};

#[expect(clippy::too_many_lines, reason = "Java fold locals and guard chain")]
#[expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]
pub(super) fn fold_inc_dec_slot(
    ctx: &mut InsTranslateCtx,
    obj: &dyn GraphTargetItem,
    value: &dyn GraphTargetItem,
    slot_index: i32,
    slot_name: Option<i32>,
    increment: bool,
) -> bool {
    let not_coerced =
        value.get_not_coerced(crate::graph::item_arena::alloc_current(value.clone_box()));
    let through_dup = crate::graph::item_arena::with_item(not_coerced, |item| {
        item.get_through_duplicate(not_coerced)
    })
    .expect("unit arena installed");
    let is_target = if increment {
        crate::graph::unit_arena::must_rc(through_dup)
            .as_any()
            .downcast_ref::<IncrementAvm2Item>()
            .is_some()
    } else {
        crate::graph::unit_arena::must_rc(through_dup)
            .as_any()
            .downcast_ref::<DecrementAvm2Item>()
            .is_some()
    };
    if !is_target {
        return false;
    }
    let Some(inner_value) =
        crate::graph::item_arena::with_item(through_dup, |item| item.base().value)
            .unwrap_or_default()
            .map(crate::graph::item_arena::clone_id)
    else {
        return false;
    };
    let reg = inner_value.get_through_register(crate::graph::item_arena::alloc_current(
        inner_value.clone_box(),
    ));
    let inside_nc = crate::graph::item_arena::with_item(reg, |item| item.get_not_coerced(reg))
        .expect("unit arena installed");
    let inside = crate::graph::item_arena::with_item(inside_nc, |item| {
        item.get_through_duplicate(inside_nc)
    })
    .expect("unit arena installed");
    let inside_holder = crate::graph::unit_arena::must_rc(inside);
    let Some(get_slot) = inside_holder.as_any().downcast_ref::<GetSlotAvm2Item>() else {
        return false;
    };
    if get_slot.slot_index != slot_index || get_slot.slot_name_index != slot_name {
        return false;
    }
    let scope_ok = objects_value_equals(
        &**crate::graph::unit_arena::must_rc(
            crate::graph::item_arena::with_item(get_slot.scope, |item| {
                item.get_through_register(get_slot.scope)
            })
            .unwrap_or(get_slot.scope),
        ),
        &**crate::graph::unit_arena::must_rc(
            obj.get_through_register(crate::graph::item_arena::alloc_current(obj.clone_box())),
        ),
    );
    if !scope_ok {
        return false;
    }
    let ins_rc = ctx.ins_rc();
    let line = ctx.line_start_instruction.clone();
    let number_type = get_number_type(value);
    ctx.stack.move_to_stack(ctx.output);
    if !ctx.stack.is_empty() {
        let top = ctx.stack.peek_rc().map(|peek| {
            let nc =
                peek.get_not_coerced(crate::graph::item_arena::alloc_current(peek.clone_box()));
            crate::graph::item_arena::with_item(nc, |item| item.get_through_duplicate(nc))
                .expect("unit arena installed")
        });
        if let Some(top) = top {
            if objects_value_equals(
                &**crate::graph::unit_arena::must_rc(top),
                &**crate::graph::unit_arena::must_rc(inside),
            ) {
                let popped = ctx.stack.pop().unwrap_or(inside);
                let no_dup =
                    crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(value);
                let dup_arg_rc = no_dup
                    .base()
                    .value
                    .and_then(crate::graph::item_arena::item_rc);
                let dup_arg: &dyn GraphTargetItem = dup_arg_rc.as_deref().map_or(value, |rc| &**rc);
                crate::graph::graph_target_item::helpers::check_dup(
                    ctx.stack,
                    ctx.output,
                    &**crate::graph::unit_arena::must_rc(popped),
                    dup_arg,
                );
                push_post(
                    ctx,
                    ins_rc,
                    line,
                    crate::graph::item_arena::clone_id(inside),
                    number_type,
                    increment,
                );
                return true;
            }
            let top_is_incdec = if increment {
                crate::graph::unit_arena::must_rc(top)
                    .as_any()
                    .downcast_ref::<IncrementAvm2Item>()
                    .is_some()
            } else {
                crate::graph::unit_arena::must_rc(top)
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .is_some()
            };
            let top_inner = crate::graph::item_arena::with_item(top, |item| item.base().value)
                .unwrap_or_default()
                .map(crate::graph::item_arena::clone_id);
            if top_is_incdec
                && top_inner.is_some_and(|inner| {
                    objects_value_equals(
                        inner.as_ref(),
                        &**crate::graph::unit_arena::must_rc(inside),
                    )
                })
            {
                let popped = ctx.stack.pop().unwrap_or(inside);
                crate::graph::graph_target_item::helpers::check_dup(
                    ctx.stack,
                    ctx.output,
                    &**crate::graph::unit_arena::must_rc(popped),
                    &**crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref(value),
                );
                push_pre(
                    ctx,
                    ins_rc,
                    line,
                    crate::graph::item_arena::clone_id(inside),
                    number_type,
                    increment,
                );
                return true;
            }
        }
        add_post(
            ctx,
            ins_rc,
            line,
            crate::graph::item_arena::clone_id(inside),
            number_type,
            increment,
        );
        return true;
    }
    add_post(
        ctx,
        ins_rc,
        line,
        crate::graph::item_arena::clone_id(inside),
        number_type,
        increment,
    );
    true
}

pub(super) fn push_post(
    ctx: &mut InsTranslateCtx,
    ins: std::rc::Rc<Avm2Instruction>,
    line: Option<std::rc::Rc<Avm2Instruction>>,
    inside: Box<dyn GraphTargetItem>,
    number_type: Box<dyn GraphTargetItem>,
    increment: bool,
) {
    if increment {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PostIncrementAvm2Item::new(
                    Some(ins),
                    line,
                    crate::graph::item_arena::alloc_current(inside),
                    Some(crate::graph::item_arena::alloc_current(number_type)),
                ),
            )));
    } else {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PostDecrementAvm2Item::new(
                    Some(ins),
                    line,
                    crate::graph::item_arena::alloc_current(inside),
                    Some(crate::graph::item_arena::alloc_current(number_type)),
                ),
            )));
    }
}

pub(super) fn push_pre(
    ctx: &mut InsTranslateCtx,
    ins: std::rc::Rc<Avm2Instruction>,
    line: Option<std::rc::Rc<Avm2Instruction>>,
    inside: Box<dyn GraphTargetItem>,
    number_type: Box<dyn GraphTargetItem>,
    increment: bool,
) {
    if increment {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PreIncrementAvm2Item::new(
                    Some(ins),
                    line,
                    crate::graph::item_arena::alloc_current(inside),
                    Some(crate::graph::item_arena::alloc_current(number_type)),
                ),
            )));
    } else {
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                PreDecrementAvm2Item::new(
                    Some(ins),
                    line,
                    crate::graph::item_arena::alloc_current(inside),
                    Some(crate::graph::item_arena::alloc_current(number_type)),
                ),
            )));
    }
}

pub(super) fn add_post(
    ctx: &mut InsTranslateCtx,
    ins: std::rc::Rc<Avm2Instruction>,
    line: Option<std::rc::Rc<Avm2Instruction>>,
    inside: Box<dyn GraphTargetItem>,
    number_type: Box<dyn GraphTargetItem>,
    increment: bool,
) {
    if increment {
        ctx.stack.add_to_output(Box::new(PostIncrementAvm2Item::new(
            Some(ins),
            line,
            crate::graph::item_arena::alloc_current(inside),
            Some(crate::graph::item_arena::alloc_current(number_type)),
        )));
    } else {
        ctx.stack.add_to_output(Box::new(PostDecrementAvm2Item::new(
            Some(ins),
            line,
            crate::graph::item_arena::alloc_current(inside),
            Some(crate::graph::item_arena::alloc_current(number_type)),
        )));
    }
}
