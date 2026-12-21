// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GetLocalTypeIns.translate` split (Java object
//! sharing between stack/output items ports as clones
//! where ownership requires; identity checks in the
//! rewrites are type/temp-index based as upstream).
//! The trailing commented-out Java block (comma/chained
//! ASC variants) is not ported.

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
use crate::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item;
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::type_item::TypeItem;

use super::fold_unsigned::{fold_unsigned_local_post_update, usages_of};
use super::typed_src_of;

/// Java `GetLocalTypeIns.translate` for any register id
/// (the caller supplies `register_id(ins)`).
#[expect(
    clippy::too_many_lines,
    clippy::expect_used,
    reason = "Java translate kept whole; splice segments below; unit arena installed by translate entry points"
)]
pub fn translate_get_local(ctx: &mut InsTranslateCtx, reg_id: i32) {
    let ins_rc: Rc<crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction> =
        ctx.ins_rc();
    if reg_id == 0 {
        let class_index = ctx.local_data.class_index;
        if class_index == -1 {
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ThisAvm2Item::new(
                    Some(ins_rc),
                    ctx.line_start_instruction.clone(),
                    Some(DottedChain::parse_no_suffix(Some("global"))),
                    false,
                    false,
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
            return;
        }
        let instance_name = ctx.local_data.abc.as_ref().and_then(|abc| {
            abc.instances
                .get(usize::try_from(class_index).ok()?)
                .map(|instance| instance.name)
        });
        let Some(instance_name) = instance_name else {
            // Java: classIndex >= size -> OBJECT this.
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ThisAvm2Item::new(
                    Some(ins_rc),
                    ctx.line_start_instruction.clone(),
                    Some(DottedChain::object()),
                    false,
                    false,
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
            return;
        };
        if ctx.is_static {
            ctx.stack
                .push(crate::graph::item_arena::alloc_current(Box::new(
                    ClassAvm2Item::new_with_multiname_index(instance_name.cast_signed()),
                )));
            return;
        }
        let class_name =
            ctx.local_data
                .constants_avm2
                .as_deref()
                .map_or_else(DottedChain::empty, |constants| {
                    constants.multiname_get_name_with_namespace(
                        instance_name.cast_signed(),
                        &ctx.local_data.used_deobfuscations,
                        true,
                    )
                });
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(ThisAvm2Item::new(
                Some(ins_rc),
                ctx.line_start_instruction.clone(),
                Some(class_name),
                ctx.this_has_default_to_primitive,
                false,
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
        return;
    }

    // Java aliases the stored register item
    // (`LocalRegAVM2Item.java:73-84`); share the `Rc`.
    let computed_value = ctx.local_regs.get(&reg_id).copied();
    let computed_ir = ctx.local_regs.get(&reg_id).and_then(|item| {
        crate::graph::item_arena::with_item(*item, |item| item.base().recorded_ir.clone()).flatten()
    });
    let type_item: crate::graph::item_arena::ItemId =
        if let Some(registered) = ctx.local_reg_types.get(&reg_id) {
            *registered
        } else if let Some(computed) = &computed_value {
            crate::graph::item_arena::with_item(*computed, |item| item.return_type())
                .expect("unit arena installed")
        } else {
            crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
        };
    let mut result = LocalRegAvm2Item::new_rc(
        Some(ins_rc.clone()),
        ctx.line_start_instruction.clone(),
        reg_id,
        computed_value,
        Some(type_item),
    );
    result.set_computed_ir(computed_ir);

    ctx.stack.finish_block(ctx.output);

    if fold_unsigned_local_post_update(ctx, &result) {
        return;
    }

    // SetLocal splice: output tail is this register's
    // single-use SetLocal preceded by a PushItem.
    if splice_set_local(ctx, reg_id) {
        return;
    }

    // IncLocal/DecLocal splice into pre-increment.
    if splice_inc_dec(ctx, reg_id, &result) {
        return;
    }

    // SetProperty(Increment(SetLocal(Convert(GetProperty)))) splice.
    if super::splices::splice_set_property(ctx, reg_id) {
        return;
    }

    ctx.stack.move_to_stack(ctx.output);
    if !ctx.output.is_empty() {
        if super::splices::splice_chained(ctx, reg_id) {
            return;
        }
        ctx.stack.finish_block(ctx.output);
    }

    ctx.stack.move_to_stack(ctx.output);
    // Share the SetLocal operand rather than unfolding the
    // computed-value DAG again for each register read.
    let line = result.get_line();
    let ty = crate::ir::convert::convert_ty_opt(result.type_item);
    let computed_ir = result.computed_ir.clone();
    ctx.stack.push_ir(
        crate::graph::item_arena::alloc_current(Box::new(result)),
        crate::ir::Expr::at(
            crate::ir::ExprKind::Local {
                reg: reg_id,
                computed: computed_ir,
                ty,
                declared_ty: None,
            },
            line,
        ),
    );
}

/// Java segment: output tail `SetLocal` (same reg,
/// single use) preceded by `PushItem`.
fn splice_set_local(ctx: &mut InsTranslateCtx, reg_id: i32) -> bool {
    let Some(set_local) = ({
        {
            {
                ctx.output.last().and_then(|id| {
                    crate::graph::item_arena::current_arena().and_then(|arena| {
                        arena
                            .borrow()
                            .get(*id)
                            .as_any()
                            .downcast_ref::<SetLocalAvm2Item>()
                            .cloned()
                    })
                })
            }
        }
    }) else {
        return false;
    };
    if set_local.reg_index != reg_id {
        return false;
    }
    let Some(src) = set_local.get_src() else {
        return false;
    };
    let Some(code) = ctx.code.clone() else {
        return false;
    };
    let Ok(set_local_ip) = code.adr2pos(src.get_address()) else {
        return false;
    };
    if usages_of(ctx, set_local_ip).len() != 1 {
        return false;
    }
    if ctx.output.len() < 2
        || !{
            {
                {
                    ctx.output.get(ctx.output.len() - 2).is_some_and(|id| {
                        crate::graph::item_arena::current_arena().is_some_and(|arena| {
                            arena
                                .borrow()
                                .get(*id)
                                .as_any()
                                .downcast_ref::<PushItem>()
                                .is_some()
                        })
                    })
                }
            }
        }
    {
        return false;
    }
    let Some(tail_id) = ctx.output.pop() else {
        return false;
    };
    ctx.stack.move_to_stack(ctx.output);
    let value_rc = crate::graph::item_arena::current_arena().and_then(|arena| {
        arena
            .borrow()
            .get(tail_id)
            .base()
            .value
            .and_then(crate::graph::item_arena::item_rc)
            .clone()
    });
    if let Some(value_rc) = value_rc {
        // Java pushes the setlocal value reference;
        // share the `Rc` instead of deep-cloning it.
        ctx.stack
            .push(crate::graph::item_arena::alloc_current(Box::new(
                crate::graph::model::shared_item::SharedItem::new(std::rc::Rc::from(
                    value_rc.clone_box(),
                )),
            )));
    }
    true
}

/// Java segment: output tail `IncLocal`/`DecLocal` for
/// this register becomes pre-increment/decrement.
fn splice_inc_dec(ctx: &mut InsTranslateCtx, reg_id: i32, result: &LocalRegAvm2Item) -> bool {
    let Some(last_id) = ctx.output.last().copied() else {
        return false;
    };
    let (is_inc, reg_matches, type_item) = {
        let Some(arena) = crate::graph::item_arena::current_arena() else {
            return false;
        };
        let arena = arena.borrow();
        let last_any = arena.get(last_id).as_any();
        if let Some(inc_item) = last_any.downcast_ref::<IncLocalAvm2Item>() {
            (
                true,
                inc_item.reg_index == reg_id,
                inc_item.type_item.as_ref().map(|item| crate::graph::item_arena::clone_id(*item)),
            )
        } else if let Some(dec_item) = last_any.downcast_ref::<
            crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item,
        >() {
            (
                false,
                dec_item.reg_index == reg_id,
                dec_item.type_item.as_ref().map(|item| crate::graph::item_arena::clone_id(*item)),
            )
        } else {
            return false;
        }
    };
    if !reg_matches {
        return false;
    }
    let Some(tail_id) = ctx.output.pop() else {
        return false;
    };
    let src = crate::graph::item_arena::current_arena()
        .and_then(|arena| typed_src_of(arena.borrow().get(tail_id)));
    ctx.stack.move_to_stack(ctx.output);
    let result_box: Box<dyn GraphTargetItem> = Box::new(result.clone());
    if is_inc {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PreIncrementAvm2Item::new(
                src,
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(result_box),
                type_item.map(crate::graph::item_arena::alloc_current),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    } else {
        ctx.stack.push_auto(
            crate::graph::item_arena::alloc_current(Box::new(PreDecrementAvm2Item::new(
                src,
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(result_box),
                type_item.map(crate::graph::item_arena::alloc_current),
            ))),
            ctx.local_data,
            crate::ir::Dialect::As3,
        );
    }
    true
}
