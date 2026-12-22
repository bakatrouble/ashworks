// SPDX-License-Identifier: LGPL-3.0-or-later
//! TestIncDec4/5/6/10 segments of `handleSetProperty` (split from `incdec_local`).

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

use super::incdec_local::{
    LocalIncDec, output_set_local, push_pre_post, rewritten_getprop, set_local_value,
    unpack_set_local_incdec,
};

use super::incdec_dup_probe::dup_chain_probe;

pub(super) fn seg4_with_result(
    ctx: &mut InsTranslateCtx,
    regs: &LocalIncDec,
    name_reg: Option<i32>,
) -> bool {
    let Some((is_increment, inc_item, temp_value)) = dup_chain_probe(ctx) else {
        return false;
    };
    // st.value must be Convert(GetProperty(...)).
    let temp_rc = crate::graph::unit_arena::must_rc(temp_value);
    let Some(convert) = temp_rc.as_any().downcast_ref::<ConvertAvm2Item>() else {
        return false;
    };
    let Some(inner) = convert.base().value else {
        return false;
    };
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let Some(get_prop) = inner_rc.as_any().downcast_ref::<GetPropertyAvm2Item>().map(
        crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy,
    ) else {
        return false;
    };
    finish_dup_chain_segment(
        ctx,
        regs,
        name_reg,
        &get_prop,
        &**crate::graph::unit_arena::must_rc(inc_item),
        is_increment,
        true,
        None,
    )
}

#[expect(
    clippy::similar_names,
    reason = "inner/inner2 ids and their slot handles kept parallel"
)]
pub(super) fn seg4_no_result_air(
    ctx: &mut InsTranslateCtx,
    regs: &LocalIncDec,
    name_reg: Option<i32>,
) -> bool {
    let Some(saved) = output_set_local(ctx, 0) else {
        return false;
    };
    let Some((is_increment, inner)) = unpack_set_local_incdec(&saved) else {
        return false;
    };
    // IncDec(Convert(GetProperty(...))).
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let Some(convert) = inner_rc.as_any().downcast_ref::<ConvertAvm2Item>() else {
        return false;
    };
    let Some(inner2) = convert.base().value else {
        return false;
    };
    let inner2_rc = crate::graph::unit_arena::must_rc(inner2);
    let Some(get_prop) = inner2_rc
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .map(
            crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy,
        )
    else {
        return false;
    };
    let Some(set_loc_obj) = crate::graph::unit_arena::must_rc(get_prop.object)
        .as_any()
        .downcast_ref::<SetLocalAvm2Item>()
        .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
    else {
        return false;
    };
    let fm_rc = crate::graph::unit_arena::must_rc(get_prop.property_name);
    let Some(fm) = fm_rc.as_any().downcast_ref::<FullMultinameAvm2Item>() else {
        return false;
    };
    let Some(set_loc_name) = fm.name.and_then(|name_id| {
        crate::graph::item_arena::with_item(name_id, |name| {
            name.as_any().downcast_ref::<SetLocalAvm2Item>().map(
                crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy,
            )
        })
        .unwrap_or_default()
    }) else {
        return false;
    };
    let Some(name_reg) = name_reg else {
        return false;
    };
    if regs.value_reg != saved.reg_index
        || regs.obj_reg != set_loc_obj.reg_index
        || name_reg != set_loc_name.reg_index
    {
        return false;
    }
    let rewritten = rewritten_getprop(
        &get_prop,
        set_local_value(&set_loc_obj),
        set_local_value(&set_loc_name),
    );
    let Some(inc_item) = set_local_value(&saved) else {
        return false;
    };
    ctx.output.pop();
    ctx.stack.move_to_stack(ctx.output);
    push_pre_post(
        ctx,
        &**crate::graph::unit_arena::must_rc(inc_item),
        is_increment,
        true,
        rewritten,
        true,
    );
    true
}

/// Shared tail for dup-chain segments (4w/6w/10w):
/// reg checks (+ optional compareSame), rewrites,
/// removes the three output entries, moves to stack,
/// pushes Post.
#[expect(clippy::too_many_arguments, reason = "Java segment locals")]
fn finish_dup_chain_segment(
    ctx: &mut InsTranslateCtx,
    regs: &LocalIncDec,
    name_reg: Option<i32>,
    get_prop: &GetPropertyAvm2Item,
    inc_item: &dyn GraphTargetItem,
    is_increment: bool,
    use_name_reg: bool,
    multiname: Option<&FullMultinameAvm2Item>,
) -> bool {
    let saved_reg = output_set_local(ctx, 0).map(|saved| saved.reg_index);
    let Some(set_loc_obj) = crate::graph::unit_arena::must_rc(get_prop.object)
        .as_any()
        .downcast_ref::<SetLocalAvm2Item>()
        .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
    else {
        return false;
    };
    let fm_rc = crate::graph::unit_arena::must_rc(get_prop.property_name);
    let fm = fm_rc.as_any().downcast_ref::<FullMultinameAvm2Item>();
    let set_loc_name = fm.and_then(|fm| {
        fm.name.and_then(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |name| {
                name.as_any()
                    .downcast_ref::<SetLocalAvm2Item>()
                    .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
            })
            .unwrap_or_default()
        })
    });
    if use_name_reg {
        let (Some(name_reg), Some(set_loc_name)) = (name_reg, set_loc_name.as_ref()) else {
            return false;
        };
        if name_reg != set_loc_name.reg_index {
            return false;
        }
    } else if let Some(multiname) = multiname {
        let Some(fm) = fm else {
            return false;
        };
        if !fm.compare_same(multiname) {
            return false;
        }
    }
    if regs.obj_reg != set_loc_obj.reg_index || Some(regs.value_reg) != saved_reg {
        return false;
    }
    let name_value = if use_name_reg {
        set_loc_name.and_then(|item| set_local_value(&item))
    } else {
        None
    };
    let rewritten = rewritten_getprop(get_prop, set_local_value(&set_loc_obj), name_value);
    for _ in 0..3 {
        ctx.output.pop();
    }
    ctx.stack.move_to_stack(ctx.output);
    push_pre_post(ctx, inc_item, is_increment, true, rewritten, false);
    true
}

pub(super) fn seg6_with_result(
    ctx: &mut InsTranslateCtx,
    regs: &LocalIncDec,
    multiname: &FullMultinameAvm2Item,
) -> bool {
    let Some((is_increment, inc_item, temp_value)) = dup_chain_probe(ctx) else {
        return false;
    };
    let temp_rc = crate::graph::unit_arena::must_rc(temp_value);
    let Some(convert) = temp_rc.as_any().downcast_ref::<ConvertAvm2Item>() else {
        return false;
    };
    let Some(inner) = convert.base().value else {
        return false;
    };
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let Some(get_prop) = inner_rc.as_any().downcast_ref::<GetPropertyAvm2Item>().map(
        crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy,
    ) else {
        return false;
    };
    finish_dup_chain_segment(
        ctx,
        regs,
        None,
        &get_prop,
        &**crate::graph::unit_arena::must_rc(inc_item),
        is_increment,
        false,
        Some(multiname),
    )
}

pub(super) fn seg10_with_result(
    ctx: &mut InsTranslateCtx,
    regs: &LocalIncDec,
    multiname: &FullMultinameAvm2Item,
) -> bool {
    let Some((is_increment, inc_item, temp_value)) = dup_chain_probe(ctx) else {
        return false;
    };
    let temp_rc = crate::graph::unit_arena::must_rc(temp_value);
    let Some(get_prop) = temp_rc.as_any().downcast_ref::<GetPropertyAvm2Item>().map(
        crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy,
    ) else {
        return false;
    };
    finish_dup_chain_segment(
        ctx,
        regs,
        None,
        &get_prop,
        &**crate::graph::unit_arena::must_rc(inc_item),
        is_increment,
        false,
        Some(multiname),
    )
}

pub(super) fn seg5_with_result(
    ctx: &mut InsTranslateCtx,
    regs: &LocalIncDec,
    multiname: &FullMultinameAvm2Item,
) -> bool {
    let Some(saved) = ctx.stack.peek_rc().as_ref().and_then(|peek| {
        peek.as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
    }) else {
        return false;
    };
    let Some((is_increment, inner)) = unpack_set_local_incdec(&saved) else {
        return false;
    };
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let Some(get_prop) = inner_rc.as_any().downcast_ref::<GetPropertyAvm2Item>().map(
        crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy,
    ) else {
        return false;
    };
    let Some(set_loc_obj) = crate::graph::unit_arena::must_rc(get_prop.object)
        .as_any()
        .downcast_ref::<SetLocalAvm2Item>()
        .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
    else {
        return false;
    };
    let fm_rc = crate::graph::unit_arena::must_rc(get_prop.property_name);
    let Some(fm) = fm_rc.as_any().downcast_ref::<FullMultinameAvm2Item>() else {
        return false;
    };
    if !fm.compare_same(multiname)
        || regs.value_reg != saved.reg_index
        || regs.obj_reg != set_loc_obj.reg_index
    {
        return false;
    }
    let rewritten = rewritten_getprop(&get_prop, set_local_value(&set_loc_obj), None);
    let Some(inc_item) = set_local_value(&saved) else {
        return false;
    };
    ctx.stack.pop();
    push_pre_post(
        ctx,
        &**crate::graph::unit_arena::must_rc(inc_item),
        is_increment,
        false,
        rewritten,
        false,
    );
    true
}

pub(super) fn seg5_no_result(
    ctx: &mut InsTranslateCtx,
    regs: &LocalIncDec,
    multiname: &FullMultinameAvm2Item,
) -> bool {
    let Some(saved) = output_set_local(ctx, 0) else {
        return false;
    };
    let Some((is_increment, inner)) = unpack_set_local_incdec(&saved) else {
        return false;
    };
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let Some(get_prop) = inner_rc.as_any().downcast_ref::<GetPropertyAvm2Item>().map(
        crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item::arena_copy,
    ) else {
        return false;
    };
    let Some(set_loc_obj) = crate::graph::unit_arena::must_rc(get_prop.object)
        .as_any()
        .downcast_ref::<SetLocalAvm2Item>()
        .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
    else {
        return false;
    };
    let fm_rc = crate::graph::unit_arena::must_rc(get_prop.property_name);
    let Some(fm) = fm_rc.as_any().downcast_ref::<FullMultinameAvm2Item>() else {
        return false;
    };
    if !fm.compare_same(multiname)
        || regs.value_reg != saved.reg_index
        || regs.obj_reg != set_loc_obj.reg_index
    {
        return false;
    }
    let rewritten = rewritten_getprop(&get_prop, set_local_value(&set_loc_obj), None);
    let Some(inc_item) = set_local_value(&saved) else {
        return false;
    };
    ctx.output.pop();
    ctx.stack.move_to_stack(ctx.output);
    push_pre_post(
        ctx,
        &**crate::graph::unit_arena::must_rc(inc_item),
        is_increment,
        false,
        rewritten,
        true,
    );
    true
}
