// SPDX-License-Identifier: LGPL-3.0-or-later
//! `foldPrefixPropertyUpdate` /
//! `foldPostfixPropertyUpdate` split from
//! `handleSetProperty` (InstructionDefinition.java
//! lines 1413-1509). Java identity (`==`/`!=`) checks
//! on shared items port as structural value equality
//! (documented clone deviation, as elsewhere).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::type_item::TypeItem;

use super::super::super::localregs::get_local_type_ins::fold_unsigned::usages_of;

fn boxes_type_eq(left: &dyn GraphTargetItem, right: &dyn GraphTargetItem) -> bool {
    match (
        left.as_any().downcast_ref::<TypeItem>(),
        right.as_any().downcast_ref::<TypeItem>(),
    ) {
        (Some(left), Some(right)) => left.type_eq(right),
        _ => false,
    }
}

fn type_is(item: &dyn GraphTargetItem, expected: &TypeItem) -> bool {
    item.as_any()
        .downcast_ref::<TypeItem>()
        .is_some_and(|ty| ty.type_eq(expected))
}

fn inc_dec_inner(item: &dyn GraphTargetItem) -> Option<(bool, Box<dyn GraphTargetItem>)> {
    if let Some(inc) = item.as_any().downcast_ref::<IncrementAvm2Item>() {
        return inc
            .base()
            .value
            .as_ref()
            .map(|value| (true, value.clone_box()));
    }
    if let Some(dec) = item.as_any().downcast_ref::<DecrementAvm2Item>() {
        return dec
            .base()
            .value
            .as_ref()
            .map(|value| (false, value.clone_box()));
    }
    None
}

fn usages_contain_single(
    ctx: &InsTranslateCtx,
    saved_src: &std::rc::Rc<
        crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
    >,
    loaded_src: &std::rc::Rc<
        crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction,
    >,
) -> bool {
    let Some(code) = ctx.code.clone() else {
        return false;
    };
    let (Ok(saved_ip), Ok(loaded_ip)) = (
        code.adr2pos(saved_src.get_address()),
        code.adr2pos(loaded_src.get_address()),
    ) else {
        return false;
    };
    let usages = usages_of(ctx, saved_ip);
    usages.len() == 1 && usages.contains(&loaded_ip)
}

/// Java `foldPrefixPropertyUpdate`.
#[expect(
    clippy::too_many_lines,
    reason = "faithful port of the Java foldPrefixPropertyUpdate guard chain"
)]
pub fn fold_prefix_property_update(
    ctx: &mut InsTranslateCtx,
    obj: &dyn GraphTargetItem,
    name: &FullMultinameAvm2Item,
    value: &dyn GraphTargetItem,
) -> bool {
    // ASC duplicates the increment result before
    // storing it in a temporary register.
    let Some(obj_local) = obj.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    let Some(loaded) = value.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    if ctx.stack.is_empty() || name.name.is_some() || name.namespace.is_some() {
        return false;
    }
    let Some(saved) = ctx
        .stack
        .peek_rc()
        .as_ref()
        .and_then(|peek| peek.as_any().downcast_ref::<SetLocalAvm2Item>().cloned())
    else {
        return false;
    };
    let Some(update) = saved.base().value.as_ref().map(|item| item.clone_box()) else {
        return false;
    };
    let (Some(saved_src), Some(loaded_src)) =
        (saved.typed_instruction(), loaded.typed_instruction())
    else {
        return false;
    };
    let Some(computed) = loaded.computed_value.as_ref().map(|item| item.clone_box()) else {
        return false;
    };
    if !saved.directly_caused_by_dup
        || saved.reg_index != loaded.reg_index
        || !objects_value_equals(computed.get_through_duplicate().as_ref(), update.as_ref())
    {
        return false;
    }
    let Some((is_increment, inner)) = inc_dec_inner(update.as_ref()) else {
        return false;
    };
    let Some(property) = inner
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .cloned()
    else {
        return false;
    };
    // uint prefix updates keep a Number result on the
    // stack and coerce only the value stored back.
    let number_type = update.return_type();
    let property_object_is_find = property
        .object
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        .is_some();
    let object_matches = obj_local
        .computed_value
        .as_ref()
        .is_some_and(|computed_value| {
            objects_value_equals(property.object.as_ref(), computed_value.as_ref())
        });
    let type_matches = boxes_type_eq(number_type.as_ref(), property.return_type().as_ref())
        || (type_is(number_type.as_ref(), &TypeItem::number())
            && type_is(property.return_type().as_ref(), &TypeItem::uint()));
    if !property_object_is_find
        || !object_matches
        || !objects_value_equals(name, &*property.property_name)
        || !type_matches
    {
        return false;
    }
    if !usages_contain_single(ctx, &saved_src, &loaded_src) {
        return false;
    }

    let update_src = update
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_instruction)
            },
            crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_instruction,
        );
    let update_line = update
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_line_start)
            },
            crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_line_start,
        );
    ctx.stack.pop();
    if is_increment {
        ctx.stack.push(Box::new(PreIncrementAvm2Item::new(
            update_src,
            update_line,
            Box::new(property),
            Some(number_type),
        )));
    } else {
        ctx.stack.push(Box::new(PreDecrementAvm2Item::new(
            update_src,
            update_line,
            Box::new(property),
            Some(number_type),
        )));
    }
    true
}

/// Java `foldPostfixPropertyUpdate`.
#[expect(
    clippy::too_many_lines,
    reason = "faithful port of the Java foldPostfixPropertyUpdate guard chain"
)]
pub fn fold_postfix_property_update(
    ctx: &mut InsTranslateCtx,
    obj: &dyn GraphTargetItem,
    name: &FullMultinameAvm2Item,
    value: &dyn GraphTargetItem,
) -> bool {
    // ASC saves the old value on the stack and writes
    // the updated value through a local register.
    let Some(obj_local) = obj.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    let Some(loaded) = value.as_any().downcast_ref::<LocalRegAvm2Item>() else {
        return false;
    };
    if !ctx.stack.is_empty()
        || ctx.output.len() < 3
        || name.name.is_some()
        || name.namespace.is_some()
    {
        return false;
    }
    let start = ctx.output.len() - 3;
    let Some(original) = ctx.output[start]
        .as_any()
        .downcast_ref::<SetTemporaryItem>()
        .cloned()
    else {
        return false;
    };
    let Some(old_value) = ctx.output[start + 1]
        .as_any()
        .downcast_ref::<PushItem>()
        .and_then(|push| push.base().value.as_ref().map(|item| item.clone_box()))
        .and_then(|item| item.as_any().downcast_ref::<DuplicateSourceItem>().cloned())
    else {
        return false;
    };
    let Some(saved) = ctx.output[start + 2]
        .as_any()
        .downcast_ref::<SetLocalAvm2Item>()
        .cloned()
    else {
        return false;
    };
    let Some(update) = saved.base().value.as_ref().map(|item| item.clone_box()) else {
        return false;
    };
    let (Some(saved_src), Some(loaded_src)) =
        (saved.typed_instruction(), loaded.typed_instruction())
    else {
        return false;
    };
    let Some(computed) = loaded.computed_value.as_ref().map(|item| item.clone_box()) else {
        return false;
    };
    if saved.reg_index != loaded.reg_index
        || !objects_value_equals(computed.as_ref(), update.as_ref())
    {
        return false;
    }
    let Some((is_increment, inner)) = inc_dec_inner(update.as_ref()) else {
        return false;
    };
    let Some(duplicate) = inner.as_any().downcast_ref::<DuplicateItem>().cloned() else {
        return false;
    };
    let Some(old_value_expression) = original.base().value.as_ref().map(|item| item.clone_box())
    else {
        return false;
    };
    let mut property_expression = old_value_expression.clone_box();
    if property_expression
        .as_any()
        .downcast_ref::<ConvertAvm2Item>()
        .is_some()
        && type_is(
            property_expression.return_type().as_ref(),
            &TypeItem::number(),
        )
        && let Some(inner_value) = property_expression
            .base()
            .value
            .as_ref()
            .map(|item| item.clone_box())
    {
        property_expression = inner_value;
    }
    let Some(property) = property_expression
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .cloned()
    else {
        return false;
    };
    let number_type = update.return_type();
    let integer_update = type_is(number_type.as_ref(), &TypeItem::int())
        && type_is(property.return_type().as_ref(), &TypeItem::int());
    let number_update = type_is(number_type.as_ref(), &TypeItem::number())
        && type_is(
            old_value_expression.return_type().as_ref(),
            &TypeItem::number(),
        );
    let object_matches = obj_local
        .computed_value
        .as_ref()
        .is_some_and(|computed_value| {
            objects_value_equals(property.object.as_ref(), computed_value.as_ref())
        });
    if duplicate.temp_index != original.temp_index
        || old_value.temp_index != original.temp_index
        || !objects_value_equals(
            duplicate.get_through_duplicate().as_ref(),
            old_value_expression.as_ref(),
        )
        || !objects_value_equals(
            old_value.get_through_duplicate().as_ref(),
            old_value_expression.as_ref(),
        )
        || property
            .object
            .as_any()
            .downcast_ref::<FindPropertyAvm2Item>()
            .is_none()
        || !object_matches
        || !objects_value_equals(name, &*property.property_name)
        || !(integer_update || number_update)
    {
        return false;
    }
    if !usages_contain_single(ctx, &saved_src, &loaded_src) {
        return false;
    }

    for _ in start..ctx.output.len() {
        ctx.output.pop();
    }
    ctx.stack.move_to_stack(ctx.output);
    let update_src = update
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_instruction)
            },
            crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_instruction,
        );
    let update_line = update
        .as_any()
        .downcast_ref::<IncrementAvm2Item>()
        .map_or_else(
            || {
                update
                    .as_any()
                    .downcast_ref::<DecrementAvm2Item>()
                    .and_then(Avm2Item::typed_line_start)
            },
            crate::flash::abc::avm2::model::avm2_item::Avm2Item::typed_line_start,
        );
    if is_increment {
        ctx.stack.push(Box::new(PostIncrementAvm2Item::new(
            update_src,
            update_line,
            Box::new(property),
            Some(number_type),
        )));
    } else {
        ctx.stack.push(Box::new(PostDecrementAvm2Item::new(
            update_src,
            update_line,
            Box::new(property),
            Some(number_type),
        )));
    }
    true
}
