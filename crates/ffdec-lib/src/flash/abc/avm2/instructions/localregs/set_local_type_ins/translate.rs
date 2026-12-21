// SPDX-License-Identifier: LGPL-3.0-or-later
//! `SetLocalTypeIns.translate` split (Java object
//! sharing between stack/output items ports as clones;
//! the `top == inside` identity check ports as
//! structural value equality).

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::store_new_activation_avm2_item::StoreNewActivationAvm2Item;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::compoundable_binary_op::is_compoundable_binary_op;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::pop_item::PopItem;

use crate::flash::abc::avm2::instructions::set_type_ins::{get_number_type, handle_result};

/// Fold outcome for the inc/dec branches.
#[derive(PartialEq, Eq)]
enum Fold {
    /// Continue with the plain setlocal result.
    None,
    /// Handled (returned from translate).
    Handled,
}

/// Java `SetLocalTypeIns.translate` for any register id.
pub fn translate_set_local(ctx: &mut InsTranslateCtx, reg_id: i32) {
    let ins_rc: Rc<crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction> =
        ctx.ins_rc();
    let (value, value_ir) = ctx.pop_entry_required();
    // Java shares the operand reference between the
    // register map, the SetLocal item, and handleResult
    // (`localRegs.put(reg, value)`); wrap once and share.
    let mut value_rc: Rc<dyn GraphTargetItem> = Rc::from(value);

    if let Some(comma) = value_rc.as_any().downcast_ref::<CommaExpressionItem>() {
        if let Some(last) = comma.commands.last() {
            ctx.local_regs
                .insert(reg_id, Rc::from(crate::graph::item_arena::clone_id(*last)));
        }
    } else if value_rc.as_any().downcast_ref::<PopItem>().is_none() {
        if let Some(inner) = Rc::get_mut(&mut value_rc) {
            inner.base_mut().recorded_ir = Some(value_ir.clone());
        }
        ctx.local_regs.insert(reg_id, value_rc.clone());
    }
    *ctx.local_reg_assignment_ips.entry(reg_id).or_insert(0) += 1;

    if crate::graph::unit_arena::must_rc(value_rc.get_through_duplicate(
        crate::graph::item_arena::alloc_current(value_rc.clone_box()),
    ))
    .as_any()
    .downcast_ref::<NewActivationAvm2Item>()
    .is_some()
    {
        ctx.stack
            .add_to_output(Box::new(StoreNewActivationAvm2Item::new(
                Some(ins_rc),
                ctx.line_start_instruction.clone(),
                reg_id,
            )));
        return;
    }
    if value_rc
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        .is_some()
    {
        return;
    }

    if fold_inc_dec(ctx, value_rc.as_ref(), reg_id, true) == Fold::Handled {
        return;
    }
    if fold_inc_dec(ctx, value_rc.as_ref(), reg_id, false) == Fold::Handled {
        return;
    }

    let return_type = value_rc.return_type();
    let mut result = SetLocalAvm2Item::new_rc(
        Some(ins_rc),
        ctx.line_start_instruction.clone(),
        reg_id,
        Some(value_rc.clone()),
        Some(crate::graph::item_arena::alloc_current(
            crate::graph::item_arena::clone_id(return_type),
        )),
    );
    let not_coerced = value_rc.get_not_coerced(crate::graph::item_arena::alloc_current(
        value_rc.clone_box(),
    ));
    if is_compoundable_binary_op(&**crate::graph::unit_arena::must_rc(not_coerced))
        && let Some((left, right, operator)) =
            crate::graph::model::compoundable_binary_op::binary_op_sides(
                &**crate::graph::unit_arena::must_rc(not_coerced),
            )
    {
        let left_not_coerced =
            left.get_not_coerced(crate::graph::item_arena::alloc_current(left.clone_box()));
        if let Some(loc) = crate::graph::unit_arena::must_rc(left_not_coerced)
            .as_any()
            .downcast_ref::<LocalRegAvm2Item>()
            && loc.reg_index == reg_id
        {
            result.set_compound_value(Some(crate::graph::item_arena::alloc_current(right)));
            result.set_compound_operator(Some(operator));
        }
    }
    if value_rc.as_any().downcast_ref::<DuplicateItem>().is_some() {
        result.directly_caused_by_dup = true;
    }

    handle_result(
        value_rc,
        ctx.stack,
        ctx.output,
        ctx.local_reg_types,
        ctx.line_start_instruction.clone(),
        Box::new(result),
        reg_id,
        crate::graph::item_arena::clone_id(return_type),
    );
}

/// Java incremented/decremented fold branches.
#[expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]
#[expect(
    clippy::too_many_lines,
    reason = "faithful port of the Java fold branches"
)]
fn fold_inc_dec(
    ctx: &mut InsTranslateCtx,
    value: &dyn GraphTargetItem,
    reg_id: i32,
    increment: bool,
) -> Fold {
    let not_coerced =
        value.get_not_coerced(crate::graph::item_arena::alloc_current(value.clone_box()));
    let is_target = if increment {
        crate::graph::unit_arena::must_rc(not_coerced)
            .as_any()
            .downcast_ref::<IncrementAvm2Item>()
            .is_some()
    } else {
        crate::graph::unit_arena::must_rc(not_coerced)
            .as_any()
            .downcast_ref::<DecrementAvm2Item>()
            .is_some()
    };
    if !is_target {
        return Fold::None;
    }
    let Some(inner_value) =
        crate::graph::item_arena::with_item(not_coerced, |item| item.base().value)
            .unwrap_or_default()
            .and_then(|__value_id| {
                crate::graph::item_arena::with_item(__value_id, |item| {
                    item.get_not_coerced(__value_id)
                })
            })
    else {
        return Fold::None;
    };
    let inside = crate::graph::item_arena::with_item(inner_value, |item| {
        item.get_through_duplicate(inner_value)
    })
    .expect("unit arena installed");
    let inside_rc = crate::graph::unit_arena::must_rc(inside);
    let Some(local_reg) = inside_rc.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return Fold::None;
    };
    if local_reg.reg_index != reg_id {
        return Fold::None;
    }
    let inside_box = crate::graph::item_arena::clone_id(inside);
    let number_type = get_number_type(value);
    if !ctx.stack.is_empty() {
        let peek_box = ctx.stack.peek_rc().map(|peek| {
            let nc =
                peek.get_not_coerced(crate::graph::item_arena::alloc_current(peek.clone_box()));
            crate::graph::item_arena::with_item(nc, |item| item.get_through_duplicate(nc))
                .expect("unit arena installed")
        });
        if let Some(top) = &peek_box {
            if objects_value_equals(
                &**crate::graph::unit_arena::must_rc(*top),
                inside_box.as_ref(),
            ) {
                let popped = ctx
                    .stack
                    .pop()
                    .unwrap_or_else(|| crate::graph::item_arena::clone_id(*top));
                let dup_arg =
                    crate::graph::item_arena::with_item(not_coerced, |item| item.base().value)
                        .unwrap_or_default()
                        .map_or_else(
                            || value.clone_box(),
                            |__value_id| {
                                crate::graph::item_arena::with_item(__value_id, |item| {
                                    item.clone_box()
                                })
                                .unwrap_or_else(|| value.clone_box())
                            },
                        );
                crate::graph::graph_target_item::helpers::check_dup(
                    ctx.stack,
                    ctx.output,
                    popped.as_ref(),
                    dup_arg.as_ref(),
                );
                push_post(ctx, inside_box, number_type, increment);
                return Fold::Handled;
            }
            let top_is_inc_dec = if increment {
                crate::graph::unit_arena::must_rc(*top)
                    .as_any()
                    .downcast_ref::<IncrementAvm2Item>()
                    .is_some()
            } else {
                crate::graph::unit_arena::must_rc(*top)
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .is_some()
            };
            let top_inner = crate::graph::item_arena::with_item(*top, |item| item.base().value)
                .unwrap_or_default()
                .map(crate::graph::item_arena::clone_id);
            if top_is_inc_dec
                && top_inner
                    .as_ref()
                    .is_some_and(|inner| objects_value_equals(inner.as_ref(), inside_box.as_ref()))
            {
                let popped = ctx
                    .stack
                    .pop()
                    .unwrap_or_else(|| crate::graph::item_arena::clone_id(*top));
                crate::graph::graph_target_item::helpers::check_dup(
                    ctx.stack,
                    ctx.output,
                    popped.as_ref(),
                    value,
                );
                push_pre(ctx, inside_box, number_type, increment);
                return Fold::Handled;
            }
        }
        add_post_to_output(ctx, inside_box, number_type, increment);
        return Fold::Handled;
    }
    add_post_to_output(ctx, inside_box, number_type, increment);
    Fold::Handled
}

fn push_post(
    ctx: &mut InsTranslateCtx,
    object: Box<dyn GraphTargetItem>,
    type_item: Box<dyn GraphTargetItem>,
    increment: bool,
) {
    if increment {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PostIncrementAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(object),
                Some(crate::graph::item_arena::alloc_current(type_item)),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    } else {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PostDecrementAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(object),
                Some(crate::graph::item_arena::alloc_current(type_item)),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    }
}

fn push_pre(
    ctx: &mut InsTranslateCtx,
    object: Box<dyn GraphTargetItem>,
    type_item: Box<dyn GraphTargetItem>,
    increment: bool,
) {
    if increment {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PreIncrementAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(object),
                Some(crate::graph::item_arena::alloc_current(type_item)),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    } else {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PreDecrementAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(object),
                Some(crate::graph::item_arena::alloc_current(type_item)),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    }
}

fn add_post_to_output(
    ctx: &mut InsTranslateCtx,
    object: Box<dyn GraphTargetItem>,
    type_item: Box<dyn GraphTargetItem>,
    increment: bool,
) {
    if increment {
        ctx.stack.add_to_output(Box::new(PostIncrementAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(object),
            Some(crate::graph::item_arena::alloc_current(type_item)),
        )));
    } else {
        ctx.stack.add_to_output(Box::new(PostDecrementAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            crate::graph::item_arena::alloc_current(object),
            Some(crate::graph::item_arena::alloc_current(type_item)),
        )));
    }
}
