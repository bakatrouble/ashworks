// SPDX-License-Identifier: LGPL-3.0-or-later
//! TestIncDec3/4/5/6/10 local-register segments of
//! `handleSetProperty` (InstructionDefinition.java
//! lines 751-1160), split for the line gate. Java
//! shared-item mutations port as cloned-item rewrites
//! and `==` identity as structural equality
//! (documented deviations, as elsewhere); segments
//! that would NPE upstream on a missing
//! `nameLocalReg` are skipped instead.

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::type_item::TypeItem;

/// Shared segment inputs (Java locals).
#[expect(
    clippy::struct_field_names,
    reason = "Java local names valueLocalReg/nameLocalReg/objLocalReg share the Reg suffix"
)]
pub(super) struct LocalIncDec {
    /// Value register (Java `valueLocalReg.regIndex`).
    pub(super) value_reg: i32,
    /// Name register (Java `nameLocalReg`, may be null).
    pub(super) name_reg: Option<i32>,
    /// Object register (Java `objLocalReg.regIndex`).
    pub(super) obj_reg: i32,
}

fn inc_dec(
    item: crate::graph::item_arena::ItemId,
) -> Option<(bool, crate::graph::item_arena::ItemId)> {
    crate::graph::item_arena::with_item(item, |item| {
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

fn typed_src_line(
    item: crate::graph::item_arena::ItemId,
) -> (
    Option<std::rc::Rc<crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction>>,
    Option<std::rc::Rc<crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction>>,
) {
    crate::graph::item_arena::with_item(item, |item| {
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

pub(super) fn set_local_value(item: &SetLocalAvm2Item) -> Option<crate::graph::item_arena::ItemId> {
    item.base().value
}

/// Clone-mutate primitive: returns the rewritten
/// getprop box (object/name replaced when present).
pub(super) fn rewritten_getprop(
    get_prop: &GetPropertyAvm2Item,
    obj_value: Option<crate::graph::item_arena::ItemId>,
    name_value: Option<crate::graph::item_arena::ItemId>,
) -> crate::graph::item_arena::ItemId {
    let mut rewritten = get_prop.arena_copy();
    if let Some(obj_value) = obj_value {
        rewritten.object = obj_value;
    }
    if let Some(name_value) = name_value {
        crate::graph::item_arena::with_item_mut(rewritten.property_name, |item| {
            if let Some(fm) = item.as_any_mut().downcast_mut::<FullMultinameAvm2Item>() {
                fm.name = Some(name_value);
            }
        });
    }
    crate::graph::item_arena::alloc_current(Box::new(rewritten))
}

pub(super) fn push_pre_post(
    ctx: &mut InsTranslateCtx,
    inc_item: crate::graph::item_arena::ItemId,
    is_increment: bool,
    post: bool,
    property: crate::graph::item_arena::ItemId,
    to_output: bool,
) {
    let (src, line) = typed_src_line(inc_item);
    let number = crate::graph::item_arena::alloc_current(Box::new(TypeItem::number()));
    let new_item = match (is_increment, post) {
        (true, false) => crate::graph::item_arena::alloc_current(Box::new(
            PreIncrementAvm2Item::new(src.clone(), line.clone(), property, Some(number)),
        )),
        (false, false) => crate::graph::item_arena::alloc_current(Box::new(
            PreDecrementAvm2Item::new(src.clone(), line.clone(), property, Some(number)),
        )),
        (true, true) => crate::graph::item_arena::alloc_current(Box::new(
            PostIncrementAvm2Item::new(src, line, property, Some(number)),
        )),
        (false, true) => crate::graph::item_arena::alloc_current(Box::new(
            PostDecrementAvm2Item::new(src, line, property, Some(number)),
        )),
    };
    if to_output {
        ctx.stack.add_to_output(new_item);
    } else {
        ctx.stack.push(new_item);
    }
}

/// Output-tail SetLocal (Java
/// `output.get(output.size() - 1 - back)`).
pub(super) fn output_set_local(ctx: &InsTranslateCtx, back: usize) -> Option<SetLocalAvm2Item> {
    let index = ctx.output.len().checked_sub(back + 1)?;
    let id = ctx.output[index];
    crate::graph::item_arena::current_arena().and_then(|arena| {
        arena
            .borrow()
            .get(id)
            .as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
    })
}

/// Unpack a SetLocal holding Inc/Dec(inner): returns
/// (is_increment, inner, setlocal clone).
pub(super) fn unpack_set_local_incdec(
    set_local: &SetLocalAvm2Item,
) -> Option<(bool, crate::graph::item_arena::ItemId)> {
    let value = set_local_value(set_local)?;
    inc_dec(value)
}

/// Java segments guarded by `value`/`obj` LocalReg
/// (TestIncDec3 with/no result, TestIncDec4
/// with/no result, TestIncDec5 with/no result,
/// TestIncDec6 with result, TestIncDec10 with
/// result). Returns true when handled.
pub(super) fn try_local_reg_incdec(
    ctx: &mut InsTranslateCtx,
    regs: &LocalIncDec,
    multiname: &FullMultinameAvm2Item,
) -> bool {
    let name_reg = regs.name_reg;

    // TestIncDec3 with result (stack peek SetLocal).
    if let Some(found) = seg3_with_result(ctx, regs, name_reg) {
        let () = found;
        return true;
    }
    // TestIncDec3 no result (output tail SetLocal).
    if seg3_no_result(ctx, regs, name_reg) {
        return true;
    }
    // TestIncDec4 with result (dup chain in output).
    if super::incdec_dup::seg4_with_result(ctx, regs, name_reg) {
        return true;
    }
    // TestIncDec4 no result AIR.
    if super::incdec_dup::seg4_no_result_air(ctx, regs, name_reg) {
        return true;
    }
    // TestIncDec5 with result (stack peek, compareSame).
    if super::incdec_dup::seg5_with_result(ctx, regs, multiname) {
        return true;
    }
    // TestIncDec5 no result (output tail, compareSame).
    if super::incdec_dup::seg5_no_result(ctx, regs, multiname) {
        return true;
    }
    // TestIncDec6 with result (dup chain + Convert).
    if super::incdec_dup::seg6_with_result(ctx, regs, multiname) {
        return true;
    }
    // TestIncDec10 with result (dup chain, no Convert).
    if super::incdec_dup::seg10_with_result(ctx, regs, multiname) {
        return true;
    }
    false
}

fn seg3_with_result(
    ctx: &mut InsTranslateCtx,
    regs: &LocalIncDec,
    name_reg: Option<i32>,
) -> Option<()> {
    let saved = ctx.stack.peek_rc().as_ref().and_then(|peek| {
        peek.as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .map(crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
    })?;
    let (is_increment, inner) = unpack_set_local_incdec(&saved)?;
    let inner_rc = crate::graph::unit_arena::must_rc(inner);
    let get_prop = inner_rc
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()?
        .arena_copy();
    let set_loc_obj = crate::graph::unit_arena::must_rc(get_prop.object)
        .as_any()
        .downcast_ref::<SetLocalAvm2Item>()?
        .arena_copy();
    let fm_rc = crate::graph::unit_arena::must_rc(get_prop.property_name);
    let fm = fm_rc.as_any().downcast_ref::<FullMultinameAvm2Item>()?;
    let set_loc_name = fm.name.and_then(|__value_id| {
        crate::graph::item_arena::with_item(__value_id, |name| {
            name.as_any().downcast_ref::<SetLocalAvm2Item>().map(
                crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy,
            )
        })
        .unwrap_or_default()
    })?;
    let name_reg = name_reg?;
    if regs.value_reg != saved.reg_index
        || regs.obj_reg != set_loc_obj.reg_index
        || name_reg != set_loc_name.reg_index
    {
        return None;
    }
    let rewritten = rewritten_getprop(
        &get_prop,
        set_local_value(&set_loc_obj),
        set_local_value(&set_loc_name),
    );
    let inc_item = set_local_value(&saved)?;
    ctx.stack.pop();
    push_pre_post(ctx, inc_item, is_increment, false, rewritten, false);
    Some(())
}

fn seg3_no_result(ctx: &mut InsTranslateCtx, regs: &LocalIncDec, name_reg: Option<i32>) -> bool {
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
    push_pre_post(ctx, inc_item, is_increment, false, rewritten, true);
    true
}
