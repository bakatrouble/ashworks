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
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::type_item::TypeItem;

use super::super::get_property_ins::resolve_property_type;
use super::folds::{fold_postfix_property_update, fold_prefix_property_update};
use super::handle_compound;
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

    if !init && fold_prefix_property_update(ctx, obj.as_ref(), &multiname, value.as_ref()) {
        return;
    }
    if !init && fold_postfix_property_update(ctx, obj.as_ref(), &multiname, value.as_ref()) {
        return;
    }

    // (Upstream commented block lines 572-683 not
    // ported: dead code.)

    if seg_dup_direct(ctx, value.as_ref(), obj.as_ref()) {
        return;
    }
    if seg_dup_convert(ctx, value.as_ref(), obj.as_ref()) {
        return;
    }

    if let (Some(value_local), Some(obj_local)) = (
        value.as_any().downcast_ref::<LocalRegAvm2Item>(),
        obj.as_any().downcast_ref::<LocalRegAvm2Item>(),
    ) {
        let regs = LocalIncDec {
            value_reg: value_local.reg_index,
            name_reg: multiname
                .name
                .as_ref()
                .and_then(|name| name.as_any().downcast_ref::<LocalRegAvm2Item>())
                .map(|item| item.reg_index),
            obj_reg: obj_local.reg_index,
        };
        if try_local_reg_incdec(ctx, &regs, &multiname) {
            return;
        }
    }

    if super::incdec_air::seg_9_with_result(ctx, value.as_ref(), &multiname, multiname_index) {
        return;
    }
    if super::incdec_air::seg_9_no_result(ctx, value.as_ref(), &multiname) {
        return;
    }
    if super::incdec_air::seg_10_with_result_air(ctx, value.as_ref(), &multiname, multiname_index) {
        return;
    }
    if super::incdec_air::seg_10_no_result_air(ctx, value.as_ref(), &multiname) {
        return;
    }

    comma_name_dedup(ctx, &mut multiname);

    if super::init_vector::init_vector_segment(ctx, obj.as_ref(), value.as_ref()) {
        return;
    }

    obj = unwrap_temporary_find_property(ctx, obj);

    let resolution = resolve_property_type(ctx, obj.as_ref(), &multiname);
    let mut result: Box<dyn GraphTargetItem> = if init {
        Box::new(InitPropertyAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            obj.clone_box(),
            Box::new(multiname.clone()),
            Some(value.clone_box()),
            Some(resolution.type_item.clone_box()),
            Some(resolution.call_type.clone_box()),
            resolution.is_static,
        ))
    } else {
        Box::new(SetPropertyAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            obj.clone_box(),
            Box::new(multiname.clone()),
            Some(value.clone_box()),
            Some(resolution.type_item.clone_box()),
            Some(resolution.call_type.clone_box()),
            resolution.is_static,
        ))
    };
    if let Some(set_prop) = result.as_any_mut().downcast_mut::<SetPropertyAvm2Item>() {
        handle_compound(
            ctx,
            obj.as_ref(),
            &mut multiname,
            value.as_ref(),
            set_prop
                as &mut dyn crate::flash::abc::avm2::model::set_type_avm2_item::SetTypeAvm2Item,
        );
    } else if let Some(init_prop) = result.as_any_mut().downcast_mut::<InitPropertyAvm2Item>() {
        handle_compound(
            ctx,
            obj.as_ref(),
            &mut multiname,
            value.as_ref(),
            init_prop
                as &mut dyn crate::flash::abc::avm2::model::set_type_avm2_item::SetTypeAvm2Item,
        );
    }

    handle_result(
        std::rc::Rc::from(value),
        ctx.stack,
        ctx.output,
        ctx.local_reg_types,
        ctx.line_start_instruction.clone(),
        result,
        -1,
        resolution.type_item,
    );
}

/// TestIncDec5 no-result AIR (value is Inc/Dec of a
/// GetProperty whose object duplicates `obj`).
fn seg_dup_direct(
    ctx: &mut InsTranslateCtx,
    value: &dyn GraphTargetItem,
    obj: &dyn GraphTargetItem,
) -> bool {
    let Some((is_increment, inner)) = inc_dec(value) else {
        return false;
    };
    let Some(mut get_prop) = inner
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .cloned()
    else {
        return false;
    };
    let Some(dup) = get_prop
        .object
        .as_any()
        .downcast_ref::<DuplicateItem>()
        .cloned()
    else {
        return false;
    };
    if obj.as_any().downcast_ref::<DuplicateSourceItem>().is_none()
        || !objects_value_equals(
            dup.get_through_duplicate().as_ref(),
            obj.get_through_duplicate().as_ref(),
        )
    {
        return false;
    }
    let Some(set_temp) = output_tail_set_temp(ctx) else {
        return false;
    };
    if set_temp.temp_index != dup.temp_index {
        return false;
    }
    ctx.output.pop();
    if let Some(temp_value) = set_temp
        .base()
        .value
        .map(crate::graph::item_arena::clone_id)
    {
        get_prop.object = temp_value;
    }
    let (src, line) = typed_src_line(value);
    let type_item = inner.return_type();
    if is_increment {
        ctx.stack.add_to_output(Box::new(PreIncrementAvm2Item::new(
            src,
            line,
            Box::new(get_prop),
            Some(type_item),
        )));
    } else {
        ctx.stack.add_to_output(Box::new(PreDecrementAvm2Item::new(
            src,
            line,
            Box::new(get_prop),
            Some(type_item),
        )));
    }
    true
}

/// TestIncDec6 no-result AIR (value is
/// Inc/Dec(Convert(GetProperty(...)))).
fn seg_dup_convert(
    ctx: &mut InsTranslateCtx,
    value: &dyn GraphTargetItem,
    obj: &dyn GraphTargetItem,
) -> bool {
    let Some((is_increment, inner)) = inc_dec(value) else {
        return false;
    };
    let Some(convert) = inner.as_any().downcast_ref::<ConvertAvm2Item>() else {
        return false;
    };
    let Some(inner2) = convert.base().value.map(crate::graph::item_arena::clone_id) else {
        return false;
    };
    let Some(mut get_prop) = inner2
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .cloned()
    else {
        return false;
    };
    let Some(dup) = get_prop
        .object
        .as_any()
        .downcast_ref::<DuplicateItem>()
        .cloned()
    else {
        return false;
    };
    if obj.as_any().downcast_ref::<DuplicateSourceItem>().is_none()
        || !objects_value_equals(
            dup.get_through_duplicate().as_ref(),
            obj.get_through_duplicate().as_ref(),
        )
    {
        return false;
    }
    let Some(set_temp) = output_tail_set_temp(ctx) else {
        return false;
    };
    if set_temp.temp_index != dup.temp_index {
        return false;
    }
    ctx.output.pop();
    if let Some(temp_value) = set_temp
        .base()
        .value
        .map(crate::graph::item_arena::clone_id)
    {
        get_prop.object = temp_value;
    }
    let (src, line) = typed_src_line(value);
    if is_increment {
        ctx.stack.add_to_output(Box::new(PostIncrementAvm2Item::new(
            src,
            line,
            Box::new(get_prop),
            Some(Box::new(TypeItem::number())),
        )));
    } else {
        ctx.stack.add_to_output(Box::new(PostDecrementAvm2Item::new(
            src,
            line,
            Box::new(get_prop),
            Some(Box::new(TypeItem::number())),
        )));
    }
    true
}

/// Multiname-name Comma dedup (usage count 1).
fn comma_name_dedup(ctx: &mut InsTranslateCtx, multiname: &mut FullMultinameAvm2Item) {
    let Some(comma) = multiname
        .name
        .as_ref()
        .and_then(|name| name.as_any().downcast_ref::<CommaExpressionItem>().cloned())
    else {
        return;
    };
    if comma.commands.len() != 2 {
        return;
    }
    let (Some(set_local), Some(local_reg)) = (
        comma.commands[0]
            .as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .cloned(),
        comma.commands[1]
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
            .map(crate::graph::item_arena::clone_id);
    }
}
